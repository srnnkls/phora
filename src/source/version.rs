#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]

use std::fmt;
use std::str::FromStr;

use semver::{Version, VersionReq};
use serde::Deserialize;
use thiserror::Error;

use super::{Result, SourceError, SourceName};

#[derive(Debug, Error)]
#[error("invalid version range `{range}`: {source}")]
pub struct VersionRangeError {
    range: String,
    source: semver::Error,
}

/// A range of release versions, kept in its declared spelling.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct VersionRange {
    declared: String,
    requirement: VersionReq,
}

impl VersionRange {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.declared
    }

    /// Whether `tag` is a version tag this range allows.
    #[must_use]
    pub fn allows(&self, tag: &str) -> bool {
        tagged_version(tag).is_some_and(|version| self.requirement.matches(&version))
    }

    /// Whether the range would allow `prerelease` once released.
    fn awaits(&self, prerelease: &Version) -> bool {
        let release = Version::new(prerelease.major, prerelease.minor, prerelease.patch);
        !prerelease.pre.is_empty() && self.requirement.matches(&release)
    }
}

/// The version `X.Y.Z` or `vX.Y.Z` names.
pub(crate) fn tagged_version(tag: &str) -> Option<Version> {
    tag.strip_prefix('v').unwrap_or(tag).parse().ok()
}

impl TryFrom<String> for VersionRange {
    type Error = VersionRangeError;

    fn try_from(declared: String) -> std::result::Result<Self, VersionRangeError> {
        match VersionReq::parse(&declared) {
            Ok(requirement) => Ok(Self {
                declared,
                requirement,
            }),
            Err(source) => Err(VersionRangeError {
                range: declared,
                source,
            }),
        }
    }
}

impl FromStr for VersionRange {
    type Err = VersionRangeError;

    fn from_str(declared: &str) -> std::result::Result<Self, VersionRangeError> {
        declared.to_owned().try_into()
    }
}

impl fmt::Display for VersionRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.declared)
    }
}

/// A remote's version tags, oldest first.
pub(super) struct VersionTags(Vec<(Version, String)>);

impl VersionTags {
    pub(super) fn among<'a>(tags: impl IntoIterator<Item = &'a str>) -> Self {
        let mut releases: Vec<_> = tags
            .into_iter()
            .filter_map(|tag| Some((tagged_version(tag)?, tag.to_owned())))
            .collect();
        releases.sort();
        Self(releases)
    }

    fn unmatched(&self, range: &VersionRange) -> Unmatched {
        let Some((_, newest)) = self.0.last() else {
            return Unmatched::Untagged;
        };
        let newest = newest.clone();
        match self.0.iter().rfind(|(version, _)| range.awaits(version)) {
            Some((_, prerelease)) => Unmatched::PrereleaseOnly {
                newest,
                prerelease: prerelease.clone(),
            },
            None => Unmatched::OutOfRange { newest },
        }
    }

    fn newest_in(&self, range: &VersionRange) -> Option<&str> {
        self.0
            .iter()
            .rfind(|(version, _)| range.requirement.matches(version))
            .map(|(_, tag)| tag.as_str())
    }
}

/// Why a range matched none of a remote's version tags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unmatched {
    /// The remote has no version tags.
    Untagged,
    /// The range allows none of them; `newest` is the newest there is.
    OutOfRange { newest: String },
    /// Only prereleases fit, and the range names none; `prerelease` is the newest that does.
    PrereleaseOnly { newest: String, prerelease: String },
}

impl fmt::Display for Unmatched {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Untagged => f.write_str("the remote has no version tags"),
            Self::OutOfRange { newest } => write!(f, "the newest is {newest}"),
            Self::PrereleaseOnly { newest, prerelease } => write!(
                f,
                "the newest is {newest}. Only prereleases would fit, and a range has to name \
                 one to allow it: `{}`",
                prerelease.strip_prefix('v').unwrap_or(prerelease)
            ),
        }
    }
}

/// A range and the newest tag it allows, if any.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Pick<'a> {
    pub(super) range: &'a VersionRange,
    pub(super) tag: Option<&'a str>,
}

/// The ranges one fetch resolves against the remote's tags.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct RangeQuery {
    requested: Option<VersionRange>,
    planned: Vec<VersionRange>,
}

impl RangeQuery {
    pub(super) fn new(requested: Option<VersionRange>, mut planned: Vec<VersionRange>) -> Self {
        planned.retain(|range| requested.as_ref() != Some(range));
        Self { requested, planned }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.requested.is_none() && self.planned.is_empty()
    }

    /// A planned range may match nothing; the request it was planned for reports that.
    pub(super) fn pick<'a>(
        &'a self,
        source: &SourceName,
        tags: &'a VersionTags,
    ) -> Result<Vec<Pick<'a>>> {
        if let Some(range) = &self.requested
            && tags.newest_in(range).is_none()
        {
            return Err(SourceError::NoMatchingVersion {
                source_name: source.to_string(),
                range: range.clone(),
                reason: Box::new(tags.unmatched(range)),
            });
        }
        Ok(self
            .requested
            .iter()
            .chain(&self.planned)
            .map(|range| Pick {
                range,
                tag: tags.newest_in(range),
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(declared: &str) -> VersionRange {
        declared.parse().expect("valid range")
    }

    fn pick<'a>(declared: &str, tags: &[&'a str]) -> Option<&'a str> {
        let newest = VersionTags::among(tags.iter().copied())
            .newest_in(&range(declared))
            .map(str::to_owned)?;
        tags.iter().copied().find(|tag| *tag == newest)
    }

    #[test]
    fn a_range_allows_what_cargo_allows() {
        let cases: [(&str, &[&str], &[&str]); 10] = [
            (
                "0.1",
                &["0.1.0", "0.1.9"],
                &["0.2.0", "0.1.0-rc.1", "0.1.5-alpha.1"],
            ),
            ("0", &["0.1.0", "0.9.0"], &["1.0.0"]),
            ("0.0.3", &["0.0.3"], &["0.0.4"]),
            ("1.2", &["1.2.0", "1.9.0"], &["1.1.9", "2.0.0"]),
            ("=0.1", &["0.1.0", "0.1.9"], &["0.2.0"]),
            (
                "0.1.0-rc.1",
                &["0.1.0-rc.1", "0.1.0-rc.2", "0.1.0", "0.1.4"],
                &["0.1.5-rc.1"],
            ),
            ("*", &["3.0.0"], &["3.0.0-rc.1"]),
            (">=0.1, <0.3", &["0.2.9"], &["0.3.0", "0.3.0-rc.1"]),
            ("~1.2.3", &["1.2.3", "1.2.9"], &["1.2.2", "1.3.0"]),
            ("^1.2.3", &["1.2.3", "1.9.0"], &["1.2.2", "2.0.0"]),
        ];
        for (declared, allowed, refused) in cases {
            for tag in allowed {
                assert!(range(declared).allows(tag), "`{declared}` allows {tag}");
            }
            for tag in refused {
                assert!(!range(declared).allows(tag), "`{declared}` refuses {tag}");
            }
        }
    }

    #[test]
    fn an_unreadable_range_names_itself() {
        for declared in ["v0.1", "", ">=0.1 <0.3", "^0.1 || ^0.3"] {
            let error = declared
                .parse::<VersionRange>()
                .expect_err("not a Cargo range");
            assert!(
                error
                    .to_string()
                    .starts_with(&format!("invalid version range `{declared}`: ")),
                "{error}"
            );
        }
    }

    #[test]
    fn only_whole_versions_count_as_tags() {
        for tag in ["1.2.3", "v1.2.3", "v1.2.3-rc.1", "1.2.3+build.5"] {
            assert!(tagged_version(tag).is_some(), "{tag}");
        }
        for tag in [
            "v1",
            "v1.2",
            "loqui-v1.2.3",
            "vv1.2.3",
            "V1.2.3",
            "1.2.3.4",
            "01.2.3",
            "release",
        ] {
            assert!(tagged_version(tag).is_none(), "{tag}");
        }
    }

    #[test]
    fn the_newest_match_has_the_highest_precedence() {
        assert_eq!(
            pick(
                "0.1",
                &["v0.1.9", "v0.1.10", "v0.1.2", "v0.2.0", "v0.1.11-rc.1"]
            ),
            Some("v0.1.10")
        );
        assert_eq!(pick("0.3", &["v0.1.9", "v0.2.0"]), None);
    }

    #[test]
    fn tags_of_equal_precedence_pick_the_same_one_in_any_order() {
        for tags in [["1.0.0", "v1.0.0"], ["v1.0.0+a", "v1.0.0+b"]] {
            let [first, second] = tags;
            assert_eq!(pick("1", &[first, second]), pick("1", &[second, first]));
        }
    }

    fn unmatched(declared: &str, tags: &[&str]) -> String {
        VersionTags::among(tags.iter().copied())
            .unmatched(&range(declared))
            .to_string()
    }

    #[test]
    fn an_unmatched_range_reports_the_newest_tag() {
        assert_eq!(
            unmatched("0.3", &["v0.1.9", "v0.2.0"]),
            "the newest is v0.2.0"
        );
        assert_eq!(
            unmatched("0.3", &["latest", "v1"]),
            "the remote has no version tags"
        );
    }

    #[test]
    fn an_unmatched_range_says_when_only_a_prerelease_fits() {
        assert_eq!(
            unmatched("0.2", &["v0.1.0", "v0.2.0-rc.1", "v0.2.0-rc.2", "v0.3.0"]),
            "the newest is v0.3.0. Only prereleases would fit, and a range has to name one to \
             allow it: `0.2.0-rc.2`"
        );
        assert_eq!(
            unmatched("0.2", &["v0.1.0", "v0.3.0-rc.1"]),
            "the newest is v0.3.0-rc.1"
        );
    }

    #[test]
    fn only_the_requested_range_has_to_match() {
        let source = SourceName::trusted("loqui");
        let tags = VersionTags::among(["v0.1.0"]);

        let planned = RangeQuery::new(Some(range("0.1")), vec![range("0.1"), range("9")]);
        let picks: Vec<_> = planned
            .pick(&source, &tags)
            .expect("the requested range matches")
            .into_iter()
            .map(|pick| (pick.range.as_str(), pick.tag))
            .collect();
        assert_eq!(picks, [("0.1", Some("v0.1.0")), ("9", None)]);

        let error = RangeQuery::new(Some(range("9")), Vec::new())
            .pick(&source, &tags)
            .expect_err("nothing matches the requested range");
        assert_eq!(
            error.to_string(),
            "source loqui: no version tag matches `9`; the newest is v0.1.0"
        );
    }
}

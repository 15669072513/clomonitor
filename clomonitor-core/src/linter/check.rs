use anyhow::Result;
use serde::{Deserialize, Serialize};

use super::{
    datasource::{github, security_insights::SecurityInsights},
    metadata::{Exemption, Metadata, METADATA_FILE},
    CheckSet, LinterInput,
};

/// Type alias to represent a check identifier.
pub type CheckId = &'static str;

/// Check configuration.
pub(crate) struct CheckConfig {
    pub weight: usize,
    pub check_sets: Vec<CheckSet>,
    pub scorecard_name: Option<String>,
}

/// Input used by checks to perform their operations.
#[derive(Debug)]
pub(crate) struct CheckInput<'a> {
    pub li: &'a LinterInput,
    pub cm_md: Option<Metadata>,
    pub gh_md: github::md::MdRepository,
    pub security_insights: Result<Option<SecurityInsights>>,
}

impl CheckInput<'_> {
    pub(crate) async fn new(li: &LinterInput) -> Result<CheckInput> {
        // Get CLOMonitor metadata
        let cm_md = Metadata::from(li.root.join(METADATA_FILE))?;

        // Get GitHub metadata
        let gh_md = if li.mode == "mix" {
            github::metadata(&li.url, &li.github_token)
                .await
                .map_err(|e| {
                    e // 可以添加自定义错误转换
                })?
        } else {
            github::md::MdRepository::default()
        };

        // Get OpenSSF security insights.
        let security_insights = SecurityInsights::new(&li.root);

        // Prepare and return check input
        let ci = CheckInput {
            li,
            cm_md,
            gh_md,
            security_insights,
        };
        Ok(ci)
    }
}

/// Check output information.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckOutput<T = ()> {
    pub passed: bool,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<T>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,

    pub exempt: bool,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub exemption_reason: Option<String>,

    pub failed: bool,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub fail_reason: Option<String>,
}

impl<T> CheckOutput<T> {
    /// Create a new CheckOutput instance with the passed field set to true.
    #[must_use]
    pub fn passed() -> Self {
        Self {
            passed: true,
            ..Default::default()
        }
    }

    /// Create a new CheckOutput instance with the passed field set to false.
    #[must_use]
    pub fn not_passed() -> Self {
        Self {
            passed: false,
            ..Default::default()
        }
    }

    /// Create a new CheckOutput instance with the exempt field set to true.
    #[must_use]
    pub fn exempt() -> Self {
        Self {
            exempt: true,
            ..Default::default()
        }
    }

    /// Create a new CheckOutput instance with the failed field set to true.
    #[must_use]
    pub fn failed() -> Self {
        Self {
            failed: true,
            ..Default::default()
        }
    }

    /// Url field setter.
    #[must_use]
    pub fn url(mut self, url: Option<String>) -> CheckOutput<T> {
        self.url = url;
        self
    }

    /// Value field setter.
    #[must_use]
    pub fn value(mut self, value: Option<T>) -> CheckOutput<T> {
        self.value = value;
        self
    }

    /// Details field setter.
    #[must_use]
    pub fn details(mut self, details: Option<String>) -> CheckOutput<T> {
        self.details = details;
        self
    }

    /// Exemption reason field setter.
    #[must_use]
    pub fn exemption_reason(mut self, reason: Option<String>) -> CheckOutput<T> {
        self.exemption_reason = reason;
        self
    }

    /// Fail reason field setter.
    #[must_use]
    pub fn fail_reason(mut self, reason: Option<String>) -> CheckOutput<T> {
        self.fail_reason = reason;
        self
    }
}

impl<T> Default for CheckOutput<T> {
    fn default() -> Self {
        Self {
            passed: false,
            url: None,
            value: None,
            details: None,
            exempt: false,
            exemption_reason: None,
            failed: false,
            fail_reason: None,
        }
    }
}

impl<T> From<Exemption> for CheckOutput<T> {
    fn from(exemption: Exemption) -> Self {
        Self::exempt().exemption_reason(Some(exemption.reason))
    }
}

/// Wrapper macro that takes care of running some common pre-check operations
/// and the synchronous check function.
macro_rules! run {
    ($check:ident, $input:expr) => {
        (|| {
            // Check if this check should be skipped
            if should_skip_check($check::ID, &$input.li.check_sets) {
                return None;
            }

            // Check if an exemption has been declared for this check
            if let Some(exemption) = find_exemption($check::ID, $input.cm_md.as_ref()) {
                return Some(CheckOutput::from(exemption));
            }

            // Call sync check function and wrap returned check output in an option
            let output = match $check::check($input) {
                Ok(output) => output,
                Err(err) => {
                    // 记录错误日志（包含完整错误链）
                // println!("run操作失败日志:{} ",format!("{:#}", err) );
                    // 返回带失败原因的结果
                    CheckOutput::failed()
                        .fail_reason(Some(format!("{:#}", err)))
                }
                // Err(err) => CheckOutput::failed().fail_reason(Some(format!("{:#}", err))),
            };
            Some(output)
        })()
    };
}
pub(crate) use run;

/// Wrapper macro that takes care of running some common pre-check operations
/// and the asynchronous check function.
macro_rules! run_async {
    ($check:ident, $input:expr) => {
        async {
            // Check if this check should be skipped
            if should_skip_check($check::ID, &$input.li.check_sets) {
                return None;
            }

            // Check if an exemption has been declared for this check
            if let Some(exemption) = find_exemption($check::ID, $input.cm_md.as_ref()) {
                return Some(CheckOutput::from(exemption));
            }

            // Call async check function and wrap returned check output in an option
            let output = match $check::check($input).await {
                Ok(output) => output,
                Err(err) => {
                    // 记录错误日志（包含完整错误链）
                    // println!("run_async操作失败日志:{} ",format!("{:#}", err) );
                    // 返回带失败原因的结果
                    CheckOutput::failed()
                        .fail_reason(Some(format!("{:#}", err)))
                }
                // Err(err) => CheckOutput::failed().fail_reason(Some(format!("{:#}", err))),
            };
            Some(output)
        }
    };
}
pub(crate) use run_async;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_output_from_exemption() {
        let exemption = Exemption {
            check: "test".to_string(),
            reason: "test".to_string(),
        };

        assert_eq!(
            CheckOutput::<()>::from(exemption),
            CheckOutput {
                exempt: true,
                exemption_reason: Some("test".to_string()),
                ..Default::default()
            }
        );
    }
}

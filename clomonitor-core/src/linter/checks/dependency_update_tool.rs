use anyhow::Result;

use crate::linter::{
    check::{CheckId, CheckInput, CheckOutput},
    CheckSet,
};

/// Check identifier.
pub(crate) const ID: CheckId = "dependency_update_tool";

/// Check score weight.
pub(crate) const WEIGHT: usize = 2;

/// Check sets this check belongs to.
pub(crate) const CHECK_SETS: [CheckSet; 1] = [CheckSet::Code];

/// Check main function.
#[allow(clippy::unnecessary_wraps)]
pub(crate) fn check(_input: &CheckInput) -> Result<CheckOutput> {
    // 依赖 OpenSSF Scorecard 数据，scorecard 组件已移除，此检查由 linter 统一跳过
    Ok(CheckOutput::not_passed())
}

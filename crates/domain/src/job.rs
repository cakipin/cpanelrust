//! State machine Job Engine (`queued` -> `running` -> `retry_wait` / `needs_reconciliation` / `succeeded` / `failed`).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobStatus {
    Queued,
    Running,
    RetryWait,
    Succeeded,
    Failed,
    NeedsReconciliation,
}

impl JobStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            JobStatus::Queued => "queued",
            JobStatus::Running => "running",
            JobStatus::RetryWait => "retry_wait",
            JobStatus::Succeeded => "succeeded",
            JobStatus::Failed => "failed",
            JobStatus::NeedsReconciliation => "needs_reconciliation",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "queued" => Some(JobStatus::Queued),
            "running" => Some(JobStatus::Running),
            "retry_wait" => Some(JobStatus::RetryWait),
            "succeeded" => Some(JobStatus::Succeeded),
            "failed" => Some(JobStatus::Failed),
            "needs_reconciliation" => Some(JobStatus::NeedsReconciliation),
            _ => None,
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, JobStatus::Succeeded | JobStatus::Failed)
    }
}

pub fn can_transition(from: JobStatus, to: JobStatus) -> bool {
    use JobStatus::*;
    matches!(
        (from, to),
        (Queued, Running | Failed)
            | (
                Running,
                Succeeded | RetryWait | Failed | NeedsReconciliation
            )
            | (RetryWait, Queued | Running | Failed)
            | (NeedsReconciliation, Queued | Succeeded | Failed)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_and_invalid_transitions() {
        assert!(can_transition(JobStatus::Queued, JobStatus::Running));
        assert!(can_transition(
            JobStatus::Running,
            JobStatus::NeedsReconciliation
        ));
        assert!(can_transition(
            JobStatus::NeedsReconciliation,
            JobStatus::Queued
        ));
        assert!(!can_transition(JobStatus::Succeeded, JobStatus::Running));
        assert!(!can_transition(JobStatus::Failed, JobStatus::Queued));
        assert!(!can_transition(JobStatus::Queued, JobStatus::Succeeded));
    }
}

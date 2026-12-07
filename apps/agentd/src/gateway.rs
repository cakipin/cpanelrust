//! Agent Security Gateway (`SEC-T02`):
//! 1. Verifikasi UID peer via UDS (`SO_PEERCRED` / `getpeereid`).
//! 2. Validasi `protocol_version == 1`, `request_id` non-empty, `deadline_unix_ms > now_ms`.
//! 3. Anti-replay `request_id` dalam cache bounded (maks 10.000 entri).
use proto::v1::RequestEnvelope;
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tonic::Status;

const MAX_REPLAY_ENTRIES: usize = 10_000;
const SUPPORTED_PROTOCOL: u32 = 1;

pub struct SecurityGateway {
    allowed_uid: u32,
    seen: Mutex<HashMap<String, i64>>,
}

impl SecurityGateway {
    pub fn new(allowed_uid: u32) -> Self {
        Self {
            allowed_uid,
            seen: Mutex::new(HashMap::new()),
        }
    }

    pub fn now_ms() -> i64 {
        let dur = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        i64::try_from(dur.as_millis()).unwrap_or(i64::MAX)
    }

    pub fn verify(
        &self,
        peer_uid: Option<u32>,
        env: Option<&RequestEnvelope>,
    ) -> Result<(), Box<Status>> {
        self.verify_at(peer_uid, env, Self::now_ms())
    }

    pub fn verify_at(
        &self,
        peer_uid: Option<u32>,
        env: Option<&RequestEnvelope>,
        now_ms: i64,
    ) -> Result<(), Box<Status>> {
        match peer_uid {
            Some(uid) if uid == self.allowed_uid => {}
            other => {
                tracing::warn!(
                    ?other,
                    allowed = self.allowed_uid,
                    "SEC-T02: peer UID ditolak"
                );
                return Err(Box::new(Status::permission_denied(
                    "peer UID tidak diizinkan",
                )));
            }
        }
        let env = env.ok_or_else(|| Box::new(Status::invalid_argument("envelope wajib diisi")))?;
        if env.protocol_version != SUPPORTED_PROTOCOL {
            return Err(Box::new(Status::invalid_argument(
                "protocol_version tidak didukung",
            )));
        }
        if env.request_id.trim().is_empty() || env.request_id.len() > 128 {
            return Err(Box::new(Status::invalid_argument("request_id tidak valid")));
        }
        if env.deadline_unix_ms <= now_ms {
            return Err(Box::new(Status::deadline_exceeded(
                "request melewati deadline",
            )));
        }

        let mut guard = self
            .seen
            .lock()
            .map_err(|_| Box::new(Status::internal("gateway lock poisoned")))?;
        if guard.len() >= MAX_REPLAY_ENTRIES {
            guard.retain(|_, exp| *exp > now_ms);
            if guard.len() >= MAX_REPLAY_ENTRIES {
                guard.clear();
            }
        }
        if guard.contains_key(&env.request_id) {
            return Err(Box::new(Status::already_exists(
                "request_id replay terdeteksi",
            )));
        }
        guard.insert(env.request_id.clone(), env.deadline_unix_ms);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tonic::Code;

    fn valid_env(req_id: &str, deadline: i64) -> RequestEnvelope {
        RequestEnvelope {
            protocol_version: 1,
            request_id: req_id.into(),
            job_id: String::new(),
            correlation_id: "corr-1".into(),
            host_id: "local".into(),
            tenant_id: String::new(),
            idempotency_key: String::new(),
            deadline_unix_ms: deadline,
        }
    }

    #[test]
    fn sec_t02_rejects_wrong_uid_and_missing_uid() {
        let gw = SecurityGateway::new(1000);
        let env = valid_env("req-1", 20_000);
        assert_eq!(
            gw.verify_at(Some(0), Some(&env), 10_000)
                .unwrap_err()
                .code(),
            Code::PermissionDenied
        );
        assert_eq!(
            gw.verify_at(None, Some(&env), 10_000).unwrap_err().code(),
            Code::PermissionDenied
        );
    }

    #[test]
    fn sec_t02_rejects_replay_and_expired_deadline_and_bad_proto() {
        let gw = SecurityGateway::new(1000);

        let mut bad_proto = valid_env("req-p", 20_000);
        bad_proto.protocol_version = 99;
        assert_eq!(
            gw.verify_at(Some(1000), Some(&bad_proto), 10_000)
                .unwrap_err()
                .code(),
            Code::InvalidArgument
        );

        let expired = valid_env("req-exp", 9_000);
        assert_eq!(
            gw.verify_at(Some(1000), Some(&expired), 10_000)
                .unwrap_err()
                .code(),
            Code::DeadlineExceeded
        );

        let ok = valid_env("req-ok", 20_000);
        assert!(gw.verify_at(Some(1000), Some(&ok), 10_000).is_ok());
        // Replay request_id sama harus ditolak
        assert_eq!(
            gw.verify_at(Some(1000), Some(&ok), 10_001)
                .unwrap_err()
                .code(),
            Code::AlreadyExists
        );
    }
}

use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    SystemAdmin,
    Reseller,
    TenantAdmin,
    SiteManager,
    TenantMember,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::SystemAdmin => "system_admin",
            Role::Reseller => "reseller",
            Role::TenantAdmin => "tenant_admin",
            Role::SiteManager => "site_manager",
            Role::TenantMember => "tenant_member",
        }
    }

    pub fn parse(s: &str) -> Option<Role> {
        match s {
            "system_admin" => Some(Role::SystemAdmin),
            "reseller" => Some(Role::Reseller),
            "tenant_admin" => Some(Role::TenantAdmin),
            "site_manager" => Some(Role::SiteManager),
            "tenant_member" => Some(Role::TenantMember),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Baca resource milik tenant.
    Read,
    /// Ubah/hapus resource milik tenant.
    Write,
    /// Operasi tingkat host/sistem (firewall, SSH, update panel).
    HostAdmin,
}

/// Aktor hasil sesi server. `tenant_id` TIDAK PERNAH diambil dari input klien.
#[derive(Debug, Clone)]
pub struct Actor {
    pub user_id: Uuid,
    pub role: Role,
    pub tenant_id: Option<Uuid>,
    pub mfa_verified: bool,
}

/// Default-deny. `resource_tenant` adalah pemilik resource yang diminta.
pub fn authorize(actor: &Actor, action: Action, resource_tenant: Option<Uuid>) -> bool {
    // Admin wajib sudah lolos 2FA untuk operasi apa pun.
    if actor.role == Role::SystemAdmin && !actor.mfa_verified {
        return false;
    }
    match (actor.role, action) {
        (Role::SystemAdmin, _) => true,
        (_, Action::HostAdmin) => false,
        (Role::Reseller, _) => false, // hierarki reseller ditunda pasca-v1.0 (ADR-004)
        (Role::TenantAdmin, Action::Read | Action::Write) => owns(actor, resource_tenant),
        (Role::SiteManager, Action::Read | Action::Write) => owns(actor, resource_tenant),
        (Role::TenantMember, Action::Read) => owns(actor, resource_tenant),
        (Role::TenantMember, Action::Write) => false,
    }
}

fn owns(actor: &Actor, resource_tenant: Option<Uuid>) -> bool {
    matches!((actor.tenant_id, resource_tenant), (Some(a), Some(b)) if a == b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor(role: Role, tenant: Option<Uuid>, mfa: bool) -> Actor {
        Actor {
            user_id: Uuid::new_v4(),
            role,
            tenant_id: tenant,
            mfa_verified: mfa,
        }
    }

    #[test]
    fn tenant_isolation_idor() {
        let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
        let admin_a = actor(Role::TenantAdmin, Some(a), true);
        assert!(authorize(&admin_a, Action::Write, Some(a)));
        assert!(!authorize(&admin_a, Action::Read, Some(b)));
        assert!(!authorize(&admin_a, Action::Read, None));
    }

    #[test]
    fn member_read_only() {
        let a = Uuid::new_v4();
        let m = actor(Role::TenantMember, Some(a), true);
        assert!(authorize(&m, Action::Read, Some(a)));
        assert!(!authorize(&m, Action::Write, Some(a)));
    }

    #[test]
    fn site_manager_tenant_scoped_no_host_admin() {
        let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
        let sm = actor(Role::SiteManager, Some(a), false);
        assert!(authorize(&sm, Action::Read, Some(a)));
        assert!(authorize(&sm, Action::Write, Some(a)));
        assert!(!authorize(&sm, Action::Read, Some(b)));
        assert!(!authorize(&sm, Action::HostAdmin, None));
    }

    #[test]
    fn host_admin_only_system_admin_with_mfa() {
        let t = Uuid::new_v4();
        assert!(!authorize(
            &actor(Role::TenantAdmin, Some(t), true),
            Action::HostAdmin,
            None
        ));
        assert!(!authorize(
            &actor(Role::SystemAdmin, None, false),
            Action::HostAdmin,
            None
        ));
        assert!(authorize(
            &actor(Role::SystemAdmin, None, true),
            Action::HostAdmin,
            None
        ));
    }

    #[test]
    fn reseller_default_deny() {
        let t = Uuid::new_v4();
        assert!(!authorize(
            &actor(Role::Reseller, Some(t), true),
            Action::Read,
            Some(t)
        ));
    }

    #[test]
    fn role_roundtrip() {
        for r in [
            Role::SystemAdmin,
            Role::Reseller,
            Role::TenantAdmin,
            Role::TenantMember,
        ] {
            assert_eq!(Role::parse(r.as_str()), Some(r));
        }
        assert_eq!(Role::parse("root"), None);
    }
}

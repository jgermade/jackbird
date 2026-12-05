//! The roles of an instance (S3): each includes the ones before it. The service enforces them; the
//! interface only hides what a role may not do. From `src/helpers/roles.ts`.

use serde::{Deserialize, Serialize};

/// A role, from the least to the most.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    /// Listens.
    Listener,
    /// Edits tags.
    Editor,
    /// Manages editors and listeners.
    Admin,
    /// Manages everyone.
    Owner,
}

/// Every role, in order.
pub const ROLES: [Role; 4] = [Role::Listener, Role::Editor, Role::Admin, Role::Owner];

/// Whether `role` includes `least`.
pub fn at_least(role: Option<Role>, least: Role) -> bool {
    role.is_some_and(|role| role >= least)
}

/// Whether `actor` may add, change or remove someone with `role`: admins up to editor, owners anyone.
pub fn can_manage(actor: Option<Role>, role: Role) -> bool {
    actor == Some(Role::Owner) || (actor == Some(Role::Admin) && at_least(Some(Role::Editor), role))
}

/// The roles `actor` may give.
pub fn assignable(actor: Option<Role>) -> Vec<Role> {
    ROLES.into_iter().filter(|&role| can_manage(actor, role)).collect()
}

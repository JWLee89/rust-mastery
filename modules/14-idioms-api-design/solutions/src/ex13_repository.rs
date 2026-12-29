//! # ex13 — A repository trait at the boundary, with an in-memory implementation
//!
//! **Difficulty:** ★★★
//!
//! **Goal:** business logic (`UserService`) must not know whether users live in Postgres, a file,
//! or a `BTreeMap`. Put a trait at that boundary (a "port" in hexagonal-architecture terms),
//! implement it in memory for tests, and inject it into the service through a **generic**
//! parameter. Then show the same service also works with `Box<dyn UserRepository>` (runtime
//! choice), via a forwarding impl.
//!
//! ```text
//!   UserService<R: UserRepository>   <- domain rules: validation, normalization
//!            |  calls trait methods
//!            v
//!   trait UserRepository             <- the port: storage operations only
//!      ^                ^
//!   InMemoryUserRepository   PostgresUserRepository (not here)
//! ```
//!
//! **Repository rules:** ids start at 1 and increase; emails are unique (exact match; the service
//! normalizes before calling); `list` returns users sorted by id.
//!
//! **Service rules:** `register` trims the email and lower-cases it, requires exactly one `@`
//! with non-empty sides (`ServiceError::InvalidEmail`), trims the name and requires it non-empty
//! (`InvalidName`). Repository errors convert into `ServiceError::Repo` via `From` so `?` works.
//!
//! **Concepts:** traits as boundaries, generic DI (static dispatch, zero cost, monomorphized) vs
//! `dyn` DI (one code path, vtable call), forwarding impls (`impl<R: Repo + ?Sized> Repo for
//! Box<R>`), test doubles (a failing repo), `From` for error layering.
//!
//! **Hints (progressive):**
//! 1. `InMemoryUserRepository { users: BTreeMap<UserId, User>, next_id: u64 }`. BTreeMap gives
//!    sorted-by-id iteration for free.
//! 2. Duplicate check: `self.users.values().any(|u| u.email == email)`. (A real store would keep
//!    a second index `HashMap<String, UserId>`; see the comment in the solution.)
//! 3. The forwarding impl for `Box<R>` just calls `(**self).method(..)`.
//!
//! **Run:** `cargo test -p m14-exercises ex13`

use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UserId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub id: UserId,
    pub email: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepoError {
    NotFound(UserId),
    DuplicateEmail(String),
    Unavailable,
}

impl fmt::Display for RepoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RepoError::NotFound(id) => write!(f, "user {} not found", id.0),
            RepoError::DuplicateEmail(e) => write!(f, "email {e} already registered"),
            RepoError::Unavailable => f.write_str("storage unavailable"),
        }
    }
}

impl std::error::Error for RepoError {}

/// The port. Methods return owned `User`s: a real database can't hand out references into its
/// storage, so a trait that returned `&User` would only be implementable in memory.
pub trait UserRepository {
    fn insert(&mut self, email: &str, name: &str) -> Result<User, RepoError>;
    fn get(&self, id: UserId) -> Result<User, RepoError>;
    fn find_by_email(&self, email: &str) -> Result<Option<User>, RepoError>;
    fn update_name(&mut self, id: UserId, name: &str) -> Result<(), RepoError>;
    fn delete(&mut self, id: UserId) -> Result<User, RepoError>;
    fn list(&self) -> Result<Vec<User>, RepoError>;
}

#[derive(Debug, Default)]
pub struct InMemoryUserRepository {
    users: BTreeMap<UserId, User>,
    next_id: u64,
}

impl InMemoryUserRepository {
    pub fn new() -> Self {
        Self::default()
    }
}

impl UserRepository for InMemoryUserRepository {
    fn insert(&mut self, email: &str, name: &str) -> Result<User, RepoError> {
        // O(n) scan keeps the example small. For real volumes add `by_email: HashMap<String,
        // UserId>` and keep both maps in sync inside these methods.
        if self.users.values().any(|u| u.email == email) {
            return Err(RepoError::DuplicateEmail(email.to_owned()));
        }
        self.next_id += 1;
        let user = User {
            id: UserId(self.next_id),
            email: email.to_owned(),
            name: name.to_owned(),
        };
        self.users.insert(user.id, user.clone());
        Ok(user)
    }

    fn get(&self, id: UserId) -> Result<User, RepoError> {
        self.users.get(&id).cloned().ok_or(RepoError::NotFound(id))
    }

    fn find_by_email(&self, email: &str) -> Result<Option<User>, RepoError> {
        Ok(self.users.values().find(|u| u.email == email).cloned())
    }

    fn update_name(&mut self, id: UserId, name: &str) -> Result<(), RepoError> {
        let user = self.users.get_mut(&id).ok_or(RepoError::NotFound(id))?;
        name.clone_into(&mut user.name); // reuses the existing String buffer when it fits
        Ok(())
    }

    fn delete(&mut self, id: UserId) -> Result<User, RepoError> {
        self.users.remove(&id).ok_or(RepoError::NotFound(id))
    }

    fn list(&self) -> Result<Vec<User>, RepoError> {
        Ok(self.users.values().cloned().collect())
    }
}

/// Forwarding impl: now `Box<dyn UserRepository>` (and `Box<InMemory...>`) are repositories too,
/// so `UserService<Box<dyn UserRepository>>` works with no extra code. `?Sized` admits `dyn`.
impl<R: UserRepository + ?Sized> UserRepository for Box<R> {
    fn insert(&mut self, email: &str, name: &str) -> Result<User, RepoError> {
        (**self).insert(email, name)
    }
    fn get(&self, id: UserId) -> Result<User, RepoError> {
        (**self).get(id)
    }
    fn find_by_email(&self, email: &str) -> Result<Option<User>, RepoError> {
        (**self).find_by_email(email)
    }
    fn update_name(&mut self, id: UserId, name: &str) -> Result<(), RepoError> {
        (**self).update_name(id, name)
    }
    fn delete(&mut self, id: UserId) -> Result<User, RepoError> {
        (**self).delete(id)
    }
    fn list(&self) -> Result<Vec<User>, RepoError> {
        (**self).list()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceError {
    InvalidEmail(String),
    InvalidName,
    Repo(RepoError),
}

impl From<RepoError> for ServiceError {
    fn from(e: RepoError) -> Self {
        ServiceError::Repo(e)
    }
}

impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServiceError::InvalidEmail(e) => write!(f, "invalid email {e:?}"),
            ServiceError::InvalidName => f.write_str("name must not be empty"),
            ServiceError::Repo(_) => f.write_str("repository error"),
        }
    }
}

impl std::error::Error for ServiceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ServiceError::Repo(e) => Some(e),
            _ => None,
        }
    }
}

/// Generic over the repository: each concrete `R` gets its own monomorphized copy, calls are
/// static and inlinable. No `Box`, no vtable, unless the caller *chooses* `R = Box<dyn ..>`.
#[derive(Debug)]
pub struct UserService<R> {
    repo: R,
}

impl<R: UserRepository> UserService<R> {
    pub fn new(repo: R) -> Self {
        UserService { repo }
    }

    pub fn register(&mut self, email: &str, name: &str) -> Result<User, ServiceError> {
        let email = normalize_email(email)?;
        let name = name.trim();
        if name.is_empty() {
            return Err(ServiceError::InvalidName);
        }
        Ok(self.repo.insert(&email, name)?) // `?` converts RepoError -> ServiceError via From
    }

    pub fn rename(&mut self, id: UserId, name: &str) -> Result<User, ServiceError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(ServiceError::InvalidName);
        }
        self.repo.update_name(id, name)?;
        Ok(self.repo.get(id)?)
    }

    pub fn find(&self, email: &str) -> Result<Option<User>, ServiceError> {
        let email = normalize_email(email)?;
        Ok(self.repo.find_by_email(&email)?)
    }

    pub fn repo(&self) -> &R {
        &self.repo
    }

    pub fn into_repo(self) -> R {
        self.repo
    }
}

fn normalize_email(raw: &str) -> Result<String, ServiceError> {
    let email = raw.trim().to_lowercase();
    match email.split_once('@') {
        Some((local, domain))
            if !local.is_empty() && !domain.is_empty() && !domain.contains('@') =>
        {
            Ok(email)
        }
        _ => Err(ServiceError::InvalidEmail(raw.to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test double: every call fails. Proves the service propagates storage failures.
    struct DownRepo;
    impl UserRepository for DownRepo {
        fn insert(&mut self, _: &str, _: &str) -> Result<User, RepoError> {
            Err(RepoError::Unavailable)
        }
        fn get(&self, _: UserId) -> Result<User, RepoError> {
            Err(RepoError::Unavailable)
        }
        fn find_by_email(&self, _: &str) -> Result<Option<User>, RepoError> {
            Err(RepoError::Unavailable)
        }
        fn update_name(&mut self, _: UserId, _: &str) -> Result<(), RepoError> {
            Err(RepoError::Unavailable)
        }
        fn delete(&mut self, _: UserId) -> Result<User, RepoError> {
            Err(RepoError::Unavailable)
        }
        fn list(&self) -> Result<Vec<User>, RepoError> {
            Err(RepoError::Unavailable)
        }
    }

    #[test]
    fn repo_crud() {
        let mut r = InMemoryUserRepository::new();
        let a = r.insert("a@x.io", "Ann").unwrap();
        let b = r.insert("b@x.io", "Bob").unwrap();
        assert_eq!((a.id, b.id), (UserId(1), UserId(2)));
        assert_eq!(r.get(a.id).unwrap().name, "Ann");
        assert_eq!(r.find_by_email("b@x.io").unwrap().unwrap().id, b.id);
        assert_eq!(r.find_by_email("c@x.io").unwrap(), None);
        r.update_name(a.id, "Anna").unwrap();
        assert_eq!(r.get(a.id).unwrap().name, "Anna");
        assert_eq!(r.delete(a.id).unwrap().name, "Anna");
        assert_eq!(r.get(a.id), Err(RepoError::NotFound(a.id)));
        assert_eq!(r.delete(a.id), Err(RepoError::NotFound(a.id)));
        assert_eq!(
            r.update_name(UserId(99), "x"),
            Err(RepoError::NotFound(UserId(99)))
        );
    }

    #[test]
    fn repo_ids_never_reused_and_list_sorted() {
        let mut r = InMemoryUserRepository::new();
        let a = r.insert("a@x.io", "A").unwrap();
        r.delete(a.id).unwrap();
        let b = r.insert("b@x.io", "B").unwrap();
        let c = r.insert("c@x.io", "C").unwrap();
        assert_eq!(b.id, UserId(2), "ids are not reused after delete");
        let ids: Vec<_> = r.list().unwrap().into_iter().map(|u| u.id).collect();
        assert_eq!(ids, [b.id, c.id]);
    }

    #[test]
    fn repo_rejects_duplicate_email() {
        let mut r = InMemoryUserRepository::new();
        r.insert("a@x.io", "A").unwrap();
        assert_eq!(
            r.insert("a@x.io", "B"),
            Err(RepoError::DuplicateEmail("a@x.io".into()))
        );
        assert_eq!(r.list().unwrap().len(), 1);
    }

    #[test]
    fn service_normalizes_and_validates() {
        let mut s = UserService::new(InMemoryUserRepository::new());
        let u = s.register("  Ann@Example.COM ", "  Ann  ").unwrap();
        assert_eq!(
            (u.email.as_str(), u.name.as_str()),
            ("ann@example.com", "Ann")
        );
        assert_eq!(s.find("ANN@example.com").unwrap().map(|u| u.id), Some(u.id));
        for bad in ["", "no-at", "@x.io", "a@", "a@b@c"] {
            assert_eq!(
                s.register(bad, "N"),
                Err(ServiceError::InvalidEmail(bad.into())),
                "email {bad:?}"
            );
        }
        assert_eq!(s.register("b@x.io", "   "), Err(ServiceError::InvalidName));
    }

    #[test]
    fn service_duplicate_after_normalization() {
        let mut s = UserService::new(InMemoryUserRepository::new());
        s.register("a@x.io", "A").unwrap();
        assert_eq!(
            s.register("A@X.IO", "B"),
            Err(ServiceError::Repo(RepoError::DuplicateEmail(
                "a@x.io".into()
            )))
        );
    }

    #[test]
    fn service_rename() {
        let mut s = UserService::new(InMemoryUserRepository::new());
        let u = s.register("a@x.io", "A").unwrap();
        assert_eq!(s.rename(u.id, " Alice ").unwrap().name, "Alice");
        assert_eq!(s.rename(u.id, ""), Err(ServiceError::InvalidName));
        assert_eq!(
            s.rename(UserId(42), "x"),
            Err(ServiceError::Repo(RepoError::NotFound(UserId(42))))
        );
        assert_eq!(s.repo().list().unwrap().len(), 1);
        assert_eq!(s.into_repo().get(u.id).unwrap().name, "Alice");
    }

    #[test]
    fn service_propagates_storage_failure_with_source() {
        let mut s = UserService::new(DownRepo);
        let err = s.register("a@x.io", "A").unwrap_err();
        assert_eq!(err, ServiceError::Repo(RepoError::Unavailable));
        use std::error::Error;
        assert_eq!(err.source().unwrap().to_string(), "storage unavailable");
    }

    #[test]
    fn works_with_dyn_repository_chosen_at_runtime() {
        let use_down = false;
        let repo: Box<dyn UserRepository> = if use_down {
            Box::new(DownRepo)
        } else {
            Box::new(InMemoryUserRepository::new())
        };
        let mut s = UserService::new(repo);
        assert!(s.register("a@x.io", "A").is_ok());
        assert_eq!(s.repo().list().unwrap().len(), 1);
    }
}

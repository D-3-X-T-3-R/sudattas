//! Signup-specific limits complement the existing GraphQL IP limiter.
//! State is process-local; each instance enforces its own global ceiling.
use crate::resolvers::error::{Code, GqlError};
use std::{
    collections::{HashMap, VecDeque},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

#[derive(Default)]
struct SignupLimits {
    global: VecDeque<Instant>,
    emails: HashMap<String, VecDeque<Instant>>,
    sessions: HashMap<String, VecDeque<Instant>>,
}

fn expire(queue: &mut VecDeque<Instant>, now: Instant, window: Duration) {
    while queue
        .front()
        .is_some_and(|time| now.duration_since(*time) >= window)
    {
        queue.pop_front();
    }
}

impl SignupLimits {
    fn allow(&mut self, email: &str, session: Option<&str>, now: Instant) -> bool {
        let minute = Duration::from_secs(60);
        expire(&mut self.global, now, minute);
        self.emails.retain(|_, queue| {
            expire(queue, now, Duration::from_secs(600));
            !queue.is_empty()
        });
        self.sessions.retain(|_, queue| {
            expire(queue, now, minute);
            !queue.is_empty()
        });
        if self.global.len() >= 60
            || self.emails.get(email).is_some_and(|q| q.len() >= 3)
            || session.is_some_and(|key| self.sessions.get(key).is_some_and(|q| q.len() >= 5))
        {
            return false;
        }
        self.global.push_back(now);
        self.emails
            .entry(email.to_string())
            .or_default()
            .push_back(now);
        if let Some(key) = session {
            self.sessions
                .entry(key.to_string())
                .or_default()
                .push_back(now);
        }
        true
    }
}

pub fn check_signup(email: &str, session: Option<&str>) -> Result<(), GqlError> {
    static LIMITS: OnceLock<Mutex<SignupLimits>> = OnceLock::new();
    let allowed = LIMITS
        .get_or_init(|| Mutex::new(SignupLimits::default()))
        .lock()
        .map(|mut limits| limits.allow(&email.to_ascii_lowercase(), session, Instant::now()))
        .unwrap_or(false);
    if allowed {
        Ok(())
    } else {
        Err(GqlError::new(
            "Too many signup attempts. Please try again later.",
            Code::ResourceExhausted,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn enforces_email_session_and_global_limits_and_expiry() {
        let now = Instant::now();
        let mut limits = SignupLimits::default();
        for _ in 0..3 {
            assert!(limits.allow("a@example.com", Some("guest"), now));
        }
        assert!(!limits.allow("a@example.com", Some("other"), now));
        assert!(limits.allow("b@example.com", Some("guest"), now));
        assert!(limits.allow("c@example.com", Some("guest"), now));
        assert!(!limits.allow("d@example.com", Some("guest"), now));
        assert!(limits.allow(
            "a@example.com",
            Some("guest"),
            now + Duration::from_secs(601)
        ));
        let mut global = SignupLimits::default();
        for i in 0..60 {
            assert!(global.allow(&format!("{i}@example.com"), None, now));
        }
        assert!(!global.allow("next@example.com", None, now));
        assert!(global.allow("next@example.com", None, now + Duration::from_secs(61)));
    }
}

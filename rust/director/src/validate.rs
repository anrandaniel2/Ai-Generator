//! The check before a project may be called finished: everything the compiler
//! refuses, plus what makes a film dull or hard to follow.

use serde::Serialize;

use crate::{compile, library::Library, model::Project};

#[derive(Clone, Debug, Default, Serialize)]
pub struct Report {
    /// Must be fixed: these can't be played as written.
    pub problems: Vec<String>,
    /// Worth a look.
    pub notes: Vec<String>,
}

pub fn check(project: &Project, lib: &Library) -> Report {
    let c = compile::compile(project, lib);
    let mut r = Report { problems: c.problems, notes: c.notes };
    if project.scenes.is_empty() {
        r.problems.push("the project has no scenes".into());
    }
    for c in &project.characters {
        r.problems.extend(crate::avatar::problems(project, c.rig, &c.look).into_iter().map(|p| format!("the look of {}: {p}", c.id)));
    }
    for s in &project.scenes {
        if s.cast.is_empty() {
            r.notes.push(format!("scene '{}' has nobody in it", s.id));
        }
        for p in &s.cast {
            let still = !s.animations.iter().any(|a| a.character == p.character) && !s.moves.iter().any(|m| m.character == p.character);
            if still && s.duration > 6.0 {
                r.notes.push(format!("scene '{}': {} only stands idle for {:.0}s", s.id, p.character, s.duration));
            }
        }
        if s.duration > 9.0 && s.cameras.len() < 2 {
            r.notes.push(format!("scene '{}' has {} camera shot(s) for {:.0}s", s.id, s.cameras.len(), s.duration));
        }
    }
    r
}

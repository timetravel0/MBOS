//! Allocation-free enforcement contract used by modeld (formerly shared with the Linux broker, ADR-0026).
//! A grant is trusted only if obtained from a privileged policy compiler.
//! This does not authenticate handles or implement a kernel object table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Read,
    Write,
    Propose,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grant<'a> {
    pub principal: u32,
    pub resource: &'a str,
    pub operation: Operation,
    pub generation: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request<'a> {
    pub principal: u32,
    pub resource: &'a str,
    pub operation: Operation,
    pub generation: u64,
}
pub fn permits(grant: Grant<'_>, request: Request<'_>, active: u64) -> bool {
    active != 0
        && request.principal != 0
        && grant.generation == active
        && request.generation == active
        && grant.principal == request.principal
        && grant.resource == request.resource
        && grant.operation == request.operation
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generation_and_scope() {
        let g = Grant {
            principal: 42,
            resource: "project",
            operation: Operation::Read,
            generation: 1,
        };
        let r = Request {
            principal: 42,
            resource: "project",
            operation: Operation::Read,
            generation: 1,
        };
        assert!(permits(g, r, 1));
        assert!(!permits(g, r, 2));
        assert!(!permits(g, Request { principal: 43, ..r }, 1));
        assert!(!permits(
            g,
            Request {
                operation: Operation::Write,
                ..r
            },
            1
        ));
        assert!(!permits(
            g,
            Request {
                resource: "secret",
                ..r
            },
            1
        ));
    }
}

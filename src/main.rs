#[allow(dead_code)] // Used by #13 when command implementations adopt the process runner.
mod process;

fn main() {}

#[cfg(test)]
#[path = "main/tests.rs"]
mod tests;

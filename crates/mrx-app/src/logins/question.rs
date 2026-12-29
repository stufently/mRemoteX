/// What has become of the last question of a login.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Question {
    /// There was none, or it has its answer.
    #[default]
    None,
    Open,
    /// By a person.
    Cancelled,
}

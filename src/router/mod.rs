#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Game,
    Practice,
    Editor,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Dialog {
    New,
    Preferences,
    Sound,
    SoundCredits,
    Help,
    Resign,
    Note,
    Open,
    Finish,
    Scores,
    Continue,
    FromEditor,
    Undo,
    Exit,
}

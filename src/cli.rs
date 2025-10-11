use clap::Parser;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
pub struct Cli {
    /// Increase logging verbosity
    /// 
    /// Use multiple times for more verbosity:
    /// -v: DEBUG level
    /// -vv: TRACE level
    #[arg(short, long, action = clap::ArgAction::Count)]
    pub verbose: u8,

    /// Decrease logging verbosity
    /// 
    /// Use multiple times for less verbosity:
    /// -q: WARN level only
    /// -qq: ERROR level only
    #[arg(short, long, action = clap::ArgAction::Count)]
    pub quiet: u8,

    /// Tick rate (logic updates per second)
    #[arg(short, long, value_name = "FLOAT", default_value_t = 4.0)]
    pub tick_rate: f64,

    /// Frame rate (renders per second)
    #[arg(short, long, value_name = "FLOAT", default_value_t = 60.0)]
    pub frame_rate: f64,

    /// Optional command to run immediately
    #[arg(short, long)]
    pub command: Option<String>,
}

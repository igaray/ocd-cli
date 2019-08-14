pub mod config;
pub mod mrn;
pub mod tss;

use crate::ocd::mrn::MassRenameConfig;
use crate::ocd::tss::TimeStampSortConfig;

#[derive(Clone, Debug)]
pub enum Command {
    MassRename { config: MassRenameConfig },
    TimeStampSort { config: TimeStampSortConfig },
    // FixID3 { config: FixID3Config },
    // ElephantClient{ config: ElephantClientConfig },
    // ElephantServer{ config: ElephantServerConfig },
}

use super::*;

#[test]
fn the_layouts_match_the_sdk() {
    // Sizes from <sys/proc_info.h>, checked with the SDK's compiler.
    assert_eq!(std::mem::size_of::<VinfoStat>(), 136);
    assert_eq!(std::mem::size_of::<VnodeInfo>(), 152);
    assert_eq!(std::mem::size_of::<VnodeInfoPath>(), 1176);
    assert_eq!(std::mem::offset_of!(VnodeInfoPath, path), 152);
    assert_eq!(std::mem::size_of::<ProcVnodePathInfo>(), 2352);
}

#[test]
fn a_process_working_folder_comes_from_the_kernel() {
    let here = std::env::current_dir().unwrap();
    let found = process_cwd(std::process::id()).expect("our own folder");
    assert_eq!(found.canonicalize().unwrap(), here.canonicalize().unwrap());
    // A process that isn't there.
    assert_eq!(process_cwd(u32::MAX >> 1), None);
}

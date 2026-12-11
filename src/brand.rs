// NTCOM brand settings for the NtcomDesk update channel.
// NtcomDesk updates itself from GitHub releases of the NTCOM fork, signed with the NTCOM key.

pub const APP_NAME: &str = "NtcomDesk";
pub const UPDATE_REPO_OWNER: &str = "nhcntcom-rgb";
pub const UPDATE_REPO_NAME: &str = "rustdesk";
pub const UPDATE_KEY_ID: &str = "ntcom-2026-ed25519";
// Public half of the NTCOM update signing key (secret NTCOM_UPDATE_ED25519_SEED in GitHub Actions).
pub const UPDATE_PUBLIC_KEY: [u8; 32] = [
    76, 72, 0, 244, 66, 182, 56, 210, 86, 71, 22, 159, 221, 224, 174, 244, 132, 206, 214, 75,
    134, 213, 114, 232, 51, 33, 145, 9, 8, 229, 233, 225,
];

/// True when this build uses the NTCOM update channel instead of the stock RustDesk one.
#[inline]
pub fn is_ntcom_update_channel() -> bool {
    crate::common::get_app_name() == APP_NAME
}

/// Clients that must not self-update: custom builds other than NtcomDesk.
#[inline]
pub fn is_custom_update_client() -> bool {
    crate::common::is_custom_client() && !is_ntcom_update_channel()
}

pub fn latest_release_api_url() -> String {
    format!("https://api.github.com/repos/{UPDATE_REPO_OWNER}/{UPDATE_REPO_NAME}/releases/latest")
}

pub fn release_tag_url(tag: &str) -> String {
    format!("https://github.com/{UPDATE_REPO_OWNER}/{UPDATE_REPO_NAME}/releases/tag/{tag}")
}

pub fn release_download_prefix(release_id: &str) -> String {
    format!("https://github.com/{UPDATE_REPO_OWNER}/{UPDATE_REPO_NAME}/releases/download/{release_id}/")
}

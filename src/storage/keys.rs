use uuid::Uuid;

const IMAGE_TYPES: &[&str] = &["image/jpeg", "image/png", "image/webp", "image/gif"];
const VIDEO_TYPES: &[&str] = &["video/mp4", "video/webm", "video/quicktime"];
const IMAGE_EXTS: &[&str] = &["jpg", "png", "webp", "gif"];
const VIDEO_EXTS: &[&str] = &["mp4", "webm", "mov"];

/// Where an object lives in the single bucket. `owner_id` is the user id for
/// avatars/banners and the post id for post media. The post variants are ready
/// for the posts feature (not wired yet).
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub enum UploadKind {
    Avatar,
    Banner,
    PostImage,
    PostVideo,
}

impl UploadKind {
    /// Builds a fresh object key; a new UUID is minted on every call, so a
    /// re-upload never overwrites the previous object.
    pub fn key(self, owner_id: Uuid, ext: &str) -> String {
        let id = Uuid::new_v4();
        match self {
            UploadKind::Avatar => format!("avatars/{owner_id}/{id}.{ext}"),
            UploadKind::Banner => format!("banners/{owner_id}/{id}.{ext}"),
            UploadKind::PostImage => format!("posts/{owner_id}/images/{id}.{ext}"),
            UploadKind::PostVideo => format!("posts/{owner_id}/videos/{id}.{ext}"),
        }
    }

    fn prefix(self, owner_id: Uuid) -> String {
        match self {
            UploadKind::Avatar => format!("avatars/{owner_id}/"),
            UploadKind::Banner => format!("banners/{owner_id}/"),
            UploadKind::PostImage => format!("posts/{owner_id}/images/"),
            UploadKind::PostVideo => format!("posts/{owner_id}/videos/"),
        }
    }

    fn allowed_content_types(self) -> &'static [&'static str] {
        match self {
            UploadKind::Avatar | UploadKind::Banner | UploadKind::PostImage => IMAGE_TYPES,
            UploadKind::PostVideo => VIDEO_TYPES,
        }
    }

    fn allowed_extensions(self) -> &'static [&'static str] {
        match self {
            UploadKind::Avatar | UploadKind::Banner | UploadKind::PostImage => IMAGE_EXTS,
            UploadKind::PostVideo => VIDEO_EXTS,
        }
    }
}

/// Maps an accepted content type to its file extension, or `None` if the type
/// is not allowed for this kind.
pub fn extension_for(kind: UploadKind, content_type: &str) -> Option<&'static str> {
    if !kind.allowed_content_types().contains(&content_type) {
        return None;
    }
    Some(match content_type {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        "video/quicktime" => "mov",
        _ => return None,
    })
}

/// Trust boundary: a confirmed key must be one we could have minted for this
/// kind and owner — right prefix, fresh-UUID stem, allowed extension. Without
/// this a client could point its record at another user's object or any path.
pub fn is_valid_key(kind: UploadKind, owner_id: Uuid, key: &str) -> bool {
    let Some(rest) = key.strip_prefix(&kind.prefix(owner_id)) else {
        return false;
    };
    let Some((stem, ext)) = rest.rsplit_once('.') else {
        return false;
    };
    Uuid::parse_str(stem).is_ok() && kind.allowed_extensions().contains(&ext)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avatar_key_has_the_right_shape() {
        let owner = Uuid::new_v4();
        let key = UploadKind::Avatar.key(owner, "jpg");
        assert!(key.starts_with(&format!("avatars/{owner}/")));
        assert!(key.ends_with(".jpg"));
        assert!(is_valid_key(UploadKind::Avatar, owner, &key));

        let post = UploadKind::PostVideo.key(owner, "mp4");
        assert!(post.starts_with(&format!("posts/{owner}/videos/")));
        assert!(is_valid_key(UploadKind::PostVideo, owner, &post));
    }

    #[test]
    fn confirm_rejects_foreign_or_malformed_keys() {
        let owner = Uuid::new_v4();
        // Another user's object.
        let other = UploadKind::Avatar.key(Uuid::new_v4(), "jpg");
        assert!(!is_valid_key(UploadKind::Avatar, owner, &other));
        // Wrong kind silently swaps the prefix.
        assert!(!is_valid_key(
            UploadKind::Banner,
            owner,
            &UploadKind::Avatar.key(owner, "jpg")
        ));
        // Not a UUID stem, and a disallowed extension.
        assert!(!is_valid_key(
            UploadKind::Avatar,
            owner,
            &format!("avatars/{owner}/../../secret.jpg")
        ));
        assert!(!is_valid_key(
            UploadKind::Avatar,
            owner,
            &format!("avatars/{owner}/{}.exe", Uuid::new_v4())
        ));
    }

    #[test]
    fn extension_is_derived_from_content_type() {
        assert_eq!(extension_for(UploadKind::Avatar, "image/png"), Some("png"));
        assert_eq!(extension_for(UploadKind::PostVideo, "video/mp4"), Some("mp4"));
        // A video type is not a valid avatar, and unknown types are rejected.
        assert_eq!(extension_for(UploadKind::Avatar, "video/mp4"), None);
        assert_eq!(extension_for(UploadKind::Avatar, "application/pdf"), None);
    }
}

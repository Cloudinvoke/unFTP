use std::fmt::Debug;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use async_trait::async_trait;
use unftp_core::storage::{Fileinfo, Permissions, Result};

use crate::domain::user::User;

/**
 * A virtual file system that represents either a Cloud or file system back-end.
 */
#[whichever::dispatch(StorageBackend<User>)]
#[derive(Debug)]
pub struct ChoosingVfs {
    #[dispatch]
    pub inner: InnerVfs,
    #[allow(dead_code)]
    pub log: Arc<slog::Logger>,
}

#[whichever::dispatch]
#[derive(Debug)]
#[allow(clippy::large_enum_variant)]
pub enum InnerVfs {
    #[cfg(feature = "sbe_azblob")]
    OpenDAL(unftp_sbe_opendal::OpendalStorage),
    #[cfg(feature = "sbe_gcs")]
    Cloud(unftp_sbe_gcs::CloudStorage),
    File(unftp_sbe_fs::Filesystem),
    #[cfg(feature = "sbe_iso")]
    Iso(unftp_sbe_iso::Storage),
}

#[whichever::dispatch(Metadata)]
#[derive(Debug)]
pub enum SbeMeta {
    #[cfg(feature = "sbe_azblob")]
    OpenDAL(unftp_sbe_opendal::OpendalMetadata),
    #[cfg(feature = "sbe_gcs")]
    Cloud(unftp_sbe_gcs::object_metadata::ObjectMetadata),
    File(unftp_sbe_fs::Meta),
    #[cfg(feature = "sbe_iso")]
    Iso(unftp_sbe_iso::IsoMeta),
}

#[whichever::dispatch]
#[async_trait]
impl StorageBackend<User> for InnerVfs {
    type Metadata = SbeMeta;

    // Written out because every entry's metadata has to be converted.
    async fn list<P: AsRef<Path> + Send + Debug>(
        &self,
        user: &User,
        path: P,
    ) -> Result<Vec<Fileinfo<PathBuf, SbeMeta>>> {
        fn convert<M: unftp_core::storage::Metadata + Into<SbeMeta>>(
            entries: Vec<Fileinfo<PathBuf, M>>,
        ) -> Vec<Fileinfo<PathBuf, SbeMeta>> {
            entries
                .into_iter()
                .map(|fi| Fileinfo {
                    path: fi.path,
                    metadata: fi.metadata.into(),
                })
                .collect()
        }

        match self {
            #[cfg(feature = "sbe_azblob")]
            InnerVfs::OpenDAL(i) => i.list(user, path).await.map(convert),
            #[cfg(feature = "sbe_gcs")]
            InnerVfs::Cloud(i) => i.list(user, path).await.map(convert),
            InnerVfs::File(i) => i.list(user, path).await.map(convert),
            #[cfg(feature = "sbe_iso")]
            InnerVfs::Iso(i) => i.list(user, path).await.map(convert),
        }
    }
}

// The methods of unftp-core's traits that are forwarded to the chosen back-end. A method missing
// here falls back to the trait's default, even if the back-end has its own.
//
// `md5` is left out on purpose: the GCS back-end reads it from the object's metadata, which has none
// for composite objects, and would reply with an empty digest. The default hashes the content.

#[whichever::dispatchable(remote = unftp_core::storage::Metadata)]
trait Metadata {
    fn len(&self) -> u64;
    fn is_empty(&self) -> bool;
    fn is_dir(&self) -> bool;
    fn is_file(&self) -> bool;
    fn is_symlink(&self) -> bool;
    fn modified(&self) -> Result<SystemTime>;
    fn gid(&self) -> u32;
    fn uid(&self) -> u32;
    fn links(&self) -> u64;
    fn permissions(&self) -> Permissions;
    fn readlink(&self) -> Option<&Path>;
}

#[async_trait]
#[whichever::dispatchable(remote = unftp_core::storage::StorageBackend)]
trait StorageBackend<User> {
    type Metadata;

    fn enter(&mut self, user_detail: &User) -> std::io::Result<()>;
    fn name(&self) -> &str;
    fn supported_features(&self) -> u32;
    async fn metadata<P: AsRef<Path> + Send + Debug>(
        &self,
        user: &User,
        path: P,
    ) -> Result<Self::Metadata>;
    async fn symlink_metadata<P: AsRef<Path> + Send + Debug>(
        &self,
        user: &User,
        path: P,
    ) -> Result<Self::Metadata>;
    async fn list<P: AsRef<Path> + Send + Debug>(
        &self,
        user: &User,
        path: P,
    ) -> Result<Vec<Fileinfo<PathBuf, Self::Metadata>>>;
    async fn list_fmt<P>(&self, user: &User, path: P) -> Result<Cursor<Vec<u8>>>
    where
        P: AsRef<Path> + Send + Debug;
    async fn list_vec<P>(&self, user: &User, path: P) -> Result<Vec<String>>
    where
        P: AsRef<Path> + Send + Debug;
    async fn nlst<P>(&self, user: &User, path: P) -> std::io::Result<Cursor<Vec<u8>>>
    where
        P: AsRef<Path> + Send + Debug;
    async fn get_into<'a, P, W: ?Sized>(
        &self,
        user: &User,
        path: P,
        start_pos: u64,
        output: &'a mut W,
    ) -> Result<u64>
    where
        W: tokio::io::AsyncWrite + Unpin + Sync + Send,
        P: AsRef<Path> + Send + Debug;
    async fn get<P: AsRef<Path> + Send + Debug>(
        &self,
        user: &User,
        path: P,
        start_pos: u64,
    ) -> Result<Box<dyn tokio::io::AsyncRead + Send + Sync + Unpin>>;
    async fn put<
        P: AsRef<Path> + Send + Debug,
        R: tokio::io::AsyncRead + Send + Sync + Unpin + 'static,
    >(
        &self,
        user: &User,
        input: R,
        path: P,
        start_pos: u64,
    ) -> Result<u64>;
    async fn del<P: AsRef<Path> + Send + Debug>(&self, user: &User, path: P) -> Result<()>;
    async fn mkd<P: AsRef<Path> + Send + Debug>(&self, user: &User, path: P) -> Result<()>;
    async fn rename<P: AsRef<Path> + Send + Debug>(
        &self,
        user: &User,
        from: P,
        to: P,
    ) -> Result<()>;
    async fn rmd<P: AsRef<Path> + Send + Debug>(&self, user: &User, path: P) -> Result<()>;
    async fn cwd<P: AsRef<Path> + Send + Debug>(&self, user: &User, path: P) -> Result<()>;
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::{symlink, PermissionsExt};
    use unftp_core::storage::StorageBackend;
    use unftp_sbe_restrict::RestrictingVfs;
    use unftp_sbe_rooter::RooterVfs;

    // LIST is formatted by the back-end itself, STAT from the `SbeMeta` of each entry.
    #[tokio::test]
    async fn stat_shows_the_same_as_list() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("private");
        std::fs::write(&file, "secret").unwrap();
        std::fs::set_permissions(&file, PermissionsExt::from_mode(0o600)).unwrap();
        std::fs::hard_link(&file, dir.path().join("second")).unwrap();
        symlink("private", dir.path().join("link")).unwrap();

        let vfs: RooterVfs<RestrictingVfs<ChoosingVfs, User, SbeMeta>, User, SbeMeta> =
            RooterVfs::new(RestrictingVfs::new(ChoosingVfs {
                inner: InnerVfs::File(unftp_sbe_fs::Filesystem::new(dir.path()).unwrap()),
                log: Arc::new(slog::Logger::root(slog::Discard, slog::o!())),
            }));
        let user = User::with_defaults("test");
        let list = vfs.list_fmt(&user, "/").await.unwrap().into_inner();
        let list = String::from_utf8(list).unwrap();
        let stat = vfs.list_vec(&user, "/").await.unwrap();

        assert_eq!(stat, list.lines().collect::<Vec<_>>());
        assert!(list.contains("-rw-------            2"), "{list}");
        assert!(list.contains("link -> private"), "{list}");
    }
}

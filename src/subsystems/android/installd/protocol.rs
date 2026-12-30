//! Binder request and reply format. The shared creation path in the parent
//! owns the private receipt, independent of the Binder reply status.
use super::*;
use crate::core::constants::android::storage as storage_paths;

impl Failure {
    fn exception(exception: i32, message: impl Into<String>) -> Self {
        Self {
            exception,
            code: 0,
            message: message.into(),
        }
    }

    pub(super) fn argument(message: impl Into<String>) -> Self {
        Self::exception(EX_ILLEGAL_ARGUMENT, message)
    }

    pub(super) fn service(code: i32, message: impl Into<String>) -> Self {
        Self {
            exception: EX_SERVICE_SPECIFIC,
            code,
            message: message.into(),
        }
    }

    pub(super) fn io(error: &io::Error, what: impl std::fmt::Display) -> Self {
        use io::ErrorKind as Kind;
        let code = match error.kind() {
            Kind::NotFound => ENOENT,
            Kind::PermissionDenied if error.raw_os_error() == Some(EPERM) => EPERM,
            Kind::PermissionDenied => EACCES,
            Kind::AlreadyExists => EEXIST,
            Kind::NotADirectory => ENOTDIR,
            Kind::InvalidInput => EINVAL,
            Kind::StorageFull => ENOSPC,
            Kind::DirectoryNotEmpty => ENOTEMPTY,
            _ if error.raw_os_error() == Some(libc::ELOOP) => ELOOP,
            _ => EIO,
        };
        Self::service(code, format!("{what}: {error}"))
    }

    fn write(&self, reply: &mut Writer) {
        reply.i32(self.exception).string(&self.message).i32(0); // empty remote stack trace
        if self.exception == EX_SERVICE_SPECIFIC {
            reply.i32(self.code);
        }
    }
}

pub(super) fn transaction(method: &str) -> u32 {
    let index = METHODS.iter().position(|name| *name == method);
    index.expect("method of IInstalld") as u32 + 1
}

pub(super) fn answer(
    proof: &mut Option<(String, UnixStream)>,
    app_data: &AppData<'_>,
    call: &Call<'_>,
) -> Vec<u8> {
    let mut reply = Writer::default();
    match call.code {
        PING => {}
        INTERFACE => {
            reply.string(DESCRIPTOR);
        }
        code => {
            let method = (code as usize)
                .checked_sub(1)
                .and_then(|index| METHODS.get(index))
                .copied();
            match dispatch(proof, app_data, method, call) {
                Ok(value) => return value.bytes,
                Err(failure) => {
                    // check_installd_boot looks for "failed". The full message
                    // belongs in the Binder reply, even when stderr is unavailable.
                    let _ = writeln!(
                        io::stderr(),
                        "level=WARN event=installd.failed method={} exception={} status={}",
                        method.unwrap_or("unknown"),
                        failure.exception,
                        failure.code
                    );
                    failure.write(&mut reply);
                }
            }
        }
    }
    reply.bytes
}

fn dispatch(
    proof: &mut Option<(String, UnixStream)>,
    app_data: &AppData<'_>,
    method: Option<&str>,
    call: &Call<'_>,
) -> Result<Writer, Failure> {
    let mut input = Reader::new(call.parcel);
    input
        .interface(DESCRIPTOR)
        .map_err(|_| Failure::exception(EX_SECURITY, "unexpected interface token"))?;
    let Some(method) = method else {
        return Err(Failure::exception(
            EX_UNSUPPORTED_OPERATION,
            format!("unknown transaction {}", call.code),
        ));
    };
    // Upstream leaves a few methods open to any caller that finds the service.
    if !matches!(call.uid, AID_SYSTEM | AID_ROOT) {
        return Err(Failure::exception(
            EX_SECURITY,
            format!("UID {} is not expected UID {AID_SYSTEM}", call.uid),
        ));
    }
    let malformed = |_| Failure::exception(EX_BAD_PARCELABLE, format!("malformed {method}"));
    // Build the complete success parcel in one writer. Any failure drops
    // this buffer before answer writes its exception in a fresh parcel.
    let mut output = Writer::default();
    output.i32(0);
    match method {
        // The session mounts no external storage and has no project quotas, so
        // there is nothing to read again and nothing to enable.
        "invalidateMounts" | "setFirstBoot" => {}
        // InstalldNativeService.cpp:2017. Only DE would call
        // ensure_config_user_dirs. Revalidate the CE layout under this owner.
        "createUserData" => {
            if input.nullable_string().map_err(malformed)?.is_some()
                || input.i32().map_err(malformed)? != 0
                || input.i32().map_err(malformed)? != 0
                || input.i32().map_err(malformed)? != 2
                || !input.is_empty()
                || !call.objects.is_empty()
                || !matches!(layout::prepared_ce(&app_data.data), Ok(true))
            {
                return Err(Failure::exception(
                    EX_BAD_PARCELABLE,
                    "unsupported user storage",
                ));
            }
            let _ = writeln!(io::stderr(), "installd: createUserData internal CE user 0");
        }
        "destroyCeSnapshotsNotSpecified" => {
            // r1 InstalldNativeService.cpp:1824. Only an empty rollback
            // directory and empty retain list are admitted. Never delete.
            if input.nullable_string().map_err(malformed)?.is_some()
                || input.i32().map_err(malformed)? != 0
                || input.i32().map_err(malformed)? != 0
                || !input.is_empty()
                || !call.objects.is_empty()
                || !matches!(layout::prepared_ce(&app_data.data), Ok(true))
                || !app_data
                    .data
                    .walk(storage_paths::CE_ROLLBACK)
                    .and_then(|dir| dir.entries())
                    .is_ok_and(|entries| entries.is_empty())
            {
                return Err(Failure::service(
                    ENOSYS,
                    "unsupported CE snapshot inventory",
                ));
            }
            let _ = writeln!(io::stderr(), "installd: empty CE snapshot inventory");
        }
        "rmPackageDir" => {
            let name = input.string().map_err(malformed)?;
            let path = input.string().map_err(malformed)?;
            if !input.is_empty() || !call.objects.is_empty() {
                return Err(Failure::exception(
                    EX_BAD_PARCELABLE,
                    "unexpected package arguments",
                ));
            }
            app_data.remove_stage(&name, &path)?;
        }
        "cleanupInvalidPackageDirs" => {
            let uuid = input.nullable_string().map_err(malformed)?;
            let user = input.i32().map_err(malformed)?;
            let flags = input.i32().map_err(malformed)?;
            app_data.cleanup_invalid_package_dirs(&uuid, user, flags)?;
        }
        "fixupAppData" => {
            let uuid = input.nullable_string().map_err(malformed)?;
            let flags = input.i32().map_err(malformed)?;
            app_data.fixup_app_data(&uuid, flags)?;
        }
        "migrateAppData" => {
            let uuid = input.nullable_string().map_err(malformed)?;
            let package = input.string().map_err(malformed)?;
            let user = input.i32().map_err(malformed)?;
            let flags = input.i32().map_err(malformed)?;
            app_data.migrate_app_data(&uuid, &package, user, flags)?;
        }
        "createAppData" => {
            let args = input.parcelable(create_args).map_err(malformed)?;
            app_data::check_user(args.user)?;
            write_created(&mut output, create(proof, app_data, &args));
        }
        "createAppDataBatched" => {
            let batch = input
                .list(|item| item.parcelable(create_args))
                .map_err(malformed)?;
            for args in &batch {
                app_data::check_user(args.user)?;
            }
            output.i32(batch.len() as i32);
            for args in &batch {
                write_created(&mut output, create(proof, app_data, args));
            }
        }
        _ => {
            return Err(Failure::service(ENOSYS, format!("{method} is not ported")));
        }
    }
    Ok(output)
}

pub(super) fn create_args(fields: &mut Reader<'_>) -> io::Result<CreateArgs> {
    Ok(CreateArgs {
        uuid: fields.nullable_string()?,
        package: fields.string()?,
        user: fields.i32()?,
        flags: fields.i32()?,
        app: fields.i32()?,
        previous_app: fields.i32()?,
        seinfo: fields.string()?,
        target_sdk: fields.i32()?,
    })
}

fn write_created(output: &mut Writer, created: Created) {
    let (exception, message) = match &created.status {
        Ok(()) => (0, ""),
        Err(failure) => (failure.exception, failure.message.as_str()),
    };
    output.parcelable(|fields| {
        fields
            .i64(created.ce_inode)
            .i64(created.de_inode)
            .i32(exception)
            .string(message);
    });
}

package org.example.storage;

import android.system.ErrnoException;
import android.system.Os;
import android.system.OsConstants;
import java.io.File;

/** Changes of paths that no app owns. The system answers an errno and the app goes on. */
final class ForeignSteps {
    private static final String[] PATHS = {
        "/aether-probe", "/system", "/system/aether-probe", "/system/build.prop", "/system/absent/aether-probe",
        "/vendor/aether-probe", "/product/aether-probe", "/apex/aether-probe", "/data", "/data/aether-probe",
        "/data/data/aether-probe", "/data/data/com.android.settings/aether-probe", "/data/local/tmp/aether-probe",
        "/data/app/aether-probe", "/data/system/aether-probe", "/storage/aether-probe",
        "/storage/emulated/aether-probe", "/mnt/aether-probe", "/dev/aether-probe", "/proc/aether-probe",
        "/sys/aether-probe", "/cache/aether-probe", "/metadata/aether-probe", "/absent/aether-probe", "/", "",
        "aether-probe",
    };

    private ForeignSteps() {}

    interface Call {
        void run() throws ErrnoException;
    }

    private static String outcome(Call call) {
        try {
            call.run();
            return "ok";
        } catch (ErrnoException error) {
            return OsConstants.errnoName(error.errno);
        }
    }

    static void run(File own) {
        StorageProbe.step("identity", () -> (Os.getgid() == Os.getuid()) + " " + (Os.getegid() == Os.geteuid()));
        String mine = new File(own, "foreign").getPath();
        StorageProbe.step("foreign.own file", () -> new File(mine).createNewFile());
        StorageProbe.step("foreign.own attributes", () -> String.join(" ",
                "chown", outcome(() -> Os.chown(mine, Os.getuid(), Os.getgid())),
                "unchanged", outcome(() -> Os.chown(mine, -1, -1)),
                "to root", outcome(() -> Os.chown(mine, 0, 0)),
                "lchown", outcome(() -> Os.lchown(mine, Os.getuid(), Os.getgid()))));
        for (String path : PATHS) {
            StorageProbe.step("foreign " + path, () -> String.join(" ",
                    "mkdir", outcome(() -> Os.mkdir(path, 0777)),
                    "create", outcome(() -> Os.close(
                            Os.open(path, OsConstants.O_CREAT | OsConstants.O_RDWR, 0600))),
                    "exclusive", outcome(() -> Os.close(Os.open(
                            path, OsConstants.O_CREAT | OsConstants.O_EXCL | OsConstants.O_WRONLY, 0600))),
                    "truncate", outcome(() -> Os.close(
                            Os.open(path, OsConstants.O_WRONLY | OsConstants.O_TRUNC, 0))),
                    "chmod", outcome(() -> Os.chmod(path, 0777)),
                    "chown", outcome(() -> Os.chown(path, Os.getuid(), Os.getgid())),
                    "remove", outcome(() -> Os.remove(path)),
                    "symlink", outcome(() -> Os.symlink(mine, path)),
                    "link", outcome(() -> Os.link(mine, path)),
                    "rename to", outcome(() -> Os.rename(mine, path)),
                    "rename from", outcome(() -> Os.rename(path, mine + "-moved")),
                    "setxattr", outcome(() -> Os.setxattr(path, "user.probe", new byte[1], 0)),
                    "modified", String.valueOf(new File(path).setLastModified(1000000000000L))));
        }
        StorageProbe.step("foreign.own file after", () -> new File(mine).exists() + " " + new File(mine).delete());
    }
}

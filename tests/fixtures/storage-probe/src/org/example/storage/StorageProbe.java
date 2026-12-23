package org.example.storage;

import android.app.Application;
import android.app.usage.StorageStatsManager;
import android.content.Context;
import android.net.LocalServerSocket;
import android.net.LocalSocket;
import android.net.LocalSocketAddress;
import android.os.Debug;
import android.os.Environment;
import android.os.FileObserver;
import android.os.MemoryFile;
import android.os.StatFs;
import android.os.storage.StorageManager;
import android.os.storage.StorageVolume;
import android.system.ErrnoException;
import android.system.Os;
import android.system.OsConstants;
import android.system.StructStat;
import android.util.Log;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.RandomAccessFile;
import java.nio.MappedByteBuffer;
import java.nio.channels.FileChannel;
import java.nio.channels.FileLock;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;

/**
 * Prints one line per storage contract. The same APK runs on Android and on
 * Aether, with and without the access to all files, and the lines must match.
 * It works before the first window, so it needs no screen.
 */
public final class StorageProbe extends Application {
    interface Step {
        Object run() throws Exception;
    }

    static void step(String name, Step step) {
        Object result;
        try {
            result = step.run();
        } catch (Throwable error) {
            Throwable cause = error;
            while (cause.getCause() != null) cause = cause.getCause();
            result = cause instanceof ErrnoException
                    ? OsConstants.errnoName(((ErrnoException) cause).errno)
                    : cause.getClass().getSimpleName();
        }
        Log.i("StorageProbe", name + "=" + result);
    }

    private static void write(File file, String text, boolean append) throws Exception {
        try (FileOutputStream out = new FileOutputStream(file, append)) {
            out.write(text.getBytes(StandardCharsets.UTF_8));
        }
    }

    private static String read(File file) throws Exception {
        try (FileInputStream in = new FileInputStream(file)) {
            return new String(in.readAllBytes(), StandardCharsets.UTF_8);
        }
    }

    private static String names(File directory) {
        String[] names = directory.list();
        if (names == null) return "null";
        Arrays.sort(names);
        return Arrays.toString(names);
    }

    private static String access(File file) {
        return (file.exists() ? "e" : "-") + (file.canRead() ? "r" : "-") + (file.canWrite() ? "w" : "-");
    }

    private static String mode(File file) throws Exception {
        StructStat stat = Os.stat(file.getPath());
        return Integer.toOctalString(stat.st_mode) + " size=" + stat.st_size;
    }

    /** Creates, changes, renames and removes a file below {@code base}. */
    private static void changes(String where, File base) {
        File directory = new File(base, "aether-probe");
        File file = new File(directory, "a.txt");
        File other = new File(directory, "b.txt");
        step(where + ".mkdir", directory::mkdir);
        step(where + ".mkdir again", directory::mkdir);
        step(where + ".write", () -> {
            write(file, "one", false);
            write(file, " two", true);
            return read(file);
        });
        step(where + ".mode", () -> {
            String before = mode(file);
            Os.chmod(file.getPath(), 0777);
            return before + " chmod " + mode(file) + " directory " + mode(directory).split(" ")[0];
        });
        step(where + ".random access", () -> {
            try (RandomAccessFile access = new RandomAccessFile(file, "rw")) {
                access.seek(4);
                access.writeBytes("TWO");
                access.setLength(6);
            }
            return read(file);
        });
        step(where + ".map and lock", () -> {
            try (RandomAccessFile access = new RandomAccessFile(file, "rw");
                    FileLock lock = access.getChannel().lock()) {
                MappedByteBuffer map = access.getChannel().map(FileChannel.MapMode.READ_ONLY, 0, 3);
                return lock.isValid() + " " + (char) map.get(0);
            }
        });
        step(where + ".last modified", () -> file.setLastModified(1000000000000L) + " " + file.lastModified());
        step(where + ".exclusive", file::createNewFile);
        step(where + ".rename", () -> file.renameTo(other) + " " + names(directory));
        step(where + ".link", () -> Files.createSymbolicLink(file.toPath(), other.toPath()));
        step(where + ".delete full directory", directory::delete);
        step(where + ".delete", () -> other.delete() + " " + file.delete() + " " + directory.delete() + " " + access(directory));
    }

    private static String observed(File directory, int wanted) throws Exception {
        List<String> events = new CopyOnWriteArrayList<>();
        FileObserver observer = new FileObserver(directory, wanted) {
            @Override
            public void onEvent(int event, String name) {
                events.add(Integer.toHexString(event) + "/" + name);
            }
        };
        observer.startWatching();
        File file = new File(directory, "seen");
        File moved = new File(directory, "moved");
        File child = new File(directory, "child");
        write(file, "x", false);
        file.renameTo(moved);
        child.mkdir();
        child.delete();
        moved.delete();
        for (int i = 0; i < 100 && !events.contains("200/moved"); i++) Thread.sleep(20);
        observer.stopWatching();
        Thread.sleep(100);
        return events.toString();
    }

    @Override
    public void onCreate() {
        super.onCreate();
        File root = Environment.getExternalStorageDirectory();
        File download = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS);
        String own = "Android/data/" + getPackageName();
        StorageManager storage = getSystemService(StorageManager.class);
        StorageStatsManager stats = getSystemService(StorageStatsManager.class);

        step("state", () -> Environment.getExternalStorageState() + " emulated="
                + Environment.isExternalStorageEmulated() + " removable=" + Environment.isExternalStorageRemovable()
                + " manager=" + Environment.isExternalStorageManager() + " legacy=" + Environment.isExternalStorageLegacy());
        step("root", () -> root + " " + access(root) + " list=" + (root.list() != null));
        step("volumes", () -> {
            StringBuilder text = new StringBuilder();
            for (StorageVolume volume : storage.getStorageVolumes()) {
                text.append(volume.isPrimary()).append(volume.isEmulated()).append(volume.isRemovable())
                        .append(' ').append(volume.getUuid()).append(' ').append(volume.getState())
                        .append(' ').append(volume.getDirectory()).append(' ').append(volume.getMediaStoreVolumeName());
            }
            return text;
        });
        step("own directories", () -> getExternalFilesDir(null) + " " + getExternalFilesDir("Notes") + " "
                + getExternalCacheDir() + " " + getObbDir() + " " + Arrays.toString(getExternalMediaDirs()));
        step("own access", () -> access(getExternalFilesDir(null)) + access(getExternalCacheDir()) + access(getObbDir()));
        step("names of the root", () -> {
            File sdcard = new File("/sdcard/" + own);
            File self = new File("/storage/self/primary/" + own);
            return access(sdcard) + access(self) + " " + sdcard.getCanonicalPath();
        });

        changes("private", getFilesDir());
        changes("own", getExternalFilesDir(null));
        changes("download", download);

        step("download new file", () -> {
            File file = new File(download, "aether-probe.bin");
            write(file, "1", false);
            return read(file) + file.delete();
        });
        step("directories of the apps", () -> {
            File data = new File(root, "Android/data");
            return access(data) + " list=" + (data.list() != null) + " up=" + (new File(root, own + "/..").list() != null);
        });
        step("rename out", () -> {
            File from = new File(getFilesDir(), "from");
            write(from, "1", false);
            try {
                Os.rename(from.getPath(), new File(getExternalFilesDir(null), "to").getPath());
                return "moved";
            } finally {
                from.delete();
            }
        });
        step("space", () -> {
            StatFs space = new StatFs(root.getPath());
            return space.getBlockSizeLong() + " " + (space.getTotalBytes() > 0)
                    + (space.getAvailableBytes() <= space.getFreeBytes()) + (space.getFreeBytes() < space.getTotalBytes());
        });
        step("storage stats", () -> {
            long total = stats.getTotalBytes(StorageManager.UUID_DEFAULT);
            long free = stats.getFreeBytes(StorageManager.UUID_DEFAULT);
            return (total > 0) + " " + (free > 0 && free <= total);
        });
        step("allocatable", () -> storage.getAllocatableBytes(StorageManager.UUID_DEFAULT) > 0);
        step("allocate", () -> {
            storage.allocateBytes(StorageManager.UUID_DEFAULT, 4096);
            File file = new File(getFilesDir(), "allocated");
            try (FileOutputStream out = new FileOutputStream(file)) {
                storage.allocateBytes(out.getFD(), 65536);
            }
            return file.length() + " " + file.delete();
        });
        step("copy with attributes", () -> {
            File from = new File(getFilesDir(), "from");
            File to = new File(getExternalFilesDir(null), "to");
            write(from, "copied", false);
            from.setLastModified(1000000000000L);
            Files.copy(from.toPath(), to.toPath(), StandardCopyOption.COPY_ATTRIBUTES);
            return read(to) + " " + to.lastModified() + " " + from.delete() + to.delete();
        });
        step("uuid", () -> storage.getUuidForPath(getExternalFilesDir(null)).equals(StorageManager.UUID_DEFAULT)
                + " " + storage.getUuidForPath(getFilesDir()).equals(StorageManager.UUID_DEFAULT));

        int all = FileObserver.ALL_EVENTS & ~FileObserver.ACCESS;
        int names = FileObserver.CREATE | FileObserver.DELETE | FileObserver.MOVED_FROM | FileObserver.MOVED_TO;
        step("observer private", () -> {
            File directory = new File(getFilesDir(), "watched");
            directory.mkdir();
            return observed(directory, all);
        });
        step("observer own", () -> observed(getExternalFilesDir(null), names));
        step("observer download", () -> observed(download, names));

        step("memory file", () -> {
            MemoryFile file = new MemoryFile("probe", 16);
            file.writeBytes(new byte[] {7}, 0, 3, 1);
            byte[] back = new byte[1];
            file.readBytes(back, 3, 0, 1);
            int length = file.length();
            file.close();
            return back[0] + " " + length;
        });
        step("debug", () -> (Debug.getNativeHeapAllocatedSize() > 0) + " " + (Debug.getPss() > 0)
                + " " + Debug.isDebuggerConnected());
        Thread sockets = new Thread(() -> step("local socket", () -> {
            try (LocalServerSocket server = new LocalServerSocket("aether-probe"); LocalSocket client = new LocalSocket()) {
                client.connect(new LocalSocketAddress("aether-probe"));
                LocalSocket peer = server.accept();
                client.getOutputStream().write(42);
                int got = peer.getInputStream().read();
                boolean self = peer.getPeerCredentials().getUid() == android.os.Process.myUid();
                peer.close();
                return got + " " + self;
            }
        }));
        sockets.start();
        step("sockets", () -> {
            sockets.join(5000);
            return !sockets.isAlive();
        });
        new MediaSteps(this).run();
        ForeignSteps.run(getFilesDir());
        step("end", () -> "done");
    }
}

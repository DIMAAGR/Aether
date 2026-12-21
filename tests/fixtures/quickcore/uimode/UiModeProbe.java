package dev.aether.probes.uimode;

import android.app.Activity;
import android.app.Instrumentation;
import android.app.UiModeManager;
import android.content.Context;
import android.os.Binder;
import android.os.Bundle;
import android.os.IBinder;
import android.os.Parcel;
import android.os.Process;
import android.os.RemoteException;
import android.os.UserManager;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;

/** Observe a static UI profile through the public SDK, without changing device policy. */
public final class UiModeProbe extends Instrumentation {
    private Float cycleTarget;
    private boolean wire;

    @Override public void onCreate(Bundle arguments) {
        wire = arguments != null && "wire".equals(arguments.getString("mode"));
        if (arguments != null && (wire || "cycle".equals(arguments.getString("mode")))) {
            cycleTarget = Float.valueOf(arguments.getString("target"));
            if (cycleTarget != 0.5f && cycleTarget != -0.5f) {
                throw new IllegalArgumentException("unexpected reference contrast");
            }
        }
        start();
    }

    private void contrastStage(String stage) {
        Bundle status = new Bundle();
        status.putString("contrastStage", stage);
        sendStatus(1, status);
    }

    private static String hex(byte[] bytes) {
        StringBuilder result = new StringBuilder(bytes.length * 2);
        for (byte value : bytes) {
            result.append(Character.forDigit((value >>> 4) & 15, 16));
            result.append(Character.forDigit(value & 15, 16));
        }
        return result.toString();
    }

    private static final class RawCallback extends Binder {
        private static final String DESCRIPTOR = "android.app.IUiModeManagerCallback";
        final CountDownLatch changed = new CountDownLatch(1);
        final AtomicInteger count = new AtomicInteger();
        volatile String error;
        volatile String callbackHex;
        volatile int code, flags, callerUid, bits;
        int objectOffset, requestSize;
        String headerHex, replyHex;

        RawCallback() {
            attachInterface(null, DESCRIPTOR);
        }

        void register() {
            Parcel data = Parcel.obtain(), reply = Parcel.obtain();
            try {
                Class<?> services = Class.forName("android.os.ServiceManager");
                IBinder manager = (IBinder) services.getMethod("getService", String.class).invoke(null, "uimode");
                if (manager == null) throw new IllegalStateException("missing UI mode Binder");
                data.writeInterfaceToken("android.app.IUiModeManager");
                objectOffset = data.dataPosition();
                headerHex = hex(data.marshall());
                data.writeStrongBinder(this);
                requestSize = data.dataSize();
                if (!manager.transact(IBinder.FIRST_CALL_TRANSACTION, data, reply, 0)) {
                    throw new IllegalStateException("callback register rejected");
                }
                replyHex = hex(reply.marshall());
                reply.readException();
                reply.enforceNoDataAvail();
            } catch (ReflectiveOperationException | RemoteException e) {
                throw new IllegalStateException("callback registration failed", e);
            } finally {
                data.recycle();
                reply.recycle();
            }
        }

        @Override protected boolean onTransact(int transaction, Parcel data, Parcel reply, int callFlags)
                throws RemoteException {
            if (transaction != IBinder.FIRST_CALL_TRANSACTION) return super.onTransact(transaction, data, reply, callFlags);
            try {
                code = transaction;
                flags = callFlags;
                callerUid = Binder.getCallingUid();
                callbackHex = hex(data.marshall());
                data.enforceInterface(DESCRIPTOR);
                bits = Float.floatToRawIntBits(data.readFloat());
                data.enforceNoDataAvail();
            } catch (RuntimeException e) {
                error = e.toString();
            } finally {
                count.incrementAndGet();
                changed.countDown();
            }
            return true;
        }

        String report() {
            if (error != null) throw new IllegalStateException(error);
            return "|objectOffset=" + objectOffset + "|requestSize=" + requestSize
                    + "|headerHex=" + headerHex + "|replyHex=" + replyHex
                    + "|rawCalls=" + count.get() + "|rawCode=" + code + "|rawFlags=" + flags
                    + "|callerUid=" + callerUid + "|rawBits=" + Integer.toUnsignedLong(bits)
                    + "|callbackHex=" + callbackHex;
        }
    }

    @Override public void onStart() {
        Context context = getTargetContext();
        UserManager user = context.getSystemService(UserManager.class);
        int pid = Process.myPid();
        int uid = Process.myUid();
        int contextUid = context.getApplicationInfo().uid;
        UiModeManager named = (UiModeManager) context.getSystemService(Context.UI_MODE_SERVICE);
        UiModeManager typed = context.getSystemService(UiModeManager.class);
        Bundle result = new Bundle();
        if (named == null || named != typed || user == null || !user.isUserUnlocked()) {
            result.putString("uimode", "setup_failed");
            finish(Activity.RESULT_CANCELED, result);
            return;
        }
        int configuration = context.getResources().getConfiguration().uiMode;
        int mode = typed.getCurrentModeType();
        int night = typed.getNightMode();
        int contrast = Float.floatToRawIntBits(typed.getContrast());
        AtomicInteger firstCallbacks = new AtomicInteger();
        AtomicInteger secondCallbacks = new AtomicInteger();
        AtomicInteger callbackBits = new AtomicInteger();
        CountDownLatch changed = new CountDownLatch(1);
        RawCallback raw = wire ? new RawCallback() : null;
        if (raw != null) raw.register();
        UiModeManager.ContrastChangeListener first = value -> firstCallbacks.incrementAndGet();
        UiModeManager.ContrastChangeListener second = value -> {
            callbackBits.set(Float.floatToRawIntBits(value));
            secondCallbacks.incrementAndGet();
            changed.countDown();
        };
        typed.addContrastChangeListener(Runnable::run, second);
        try {
            typed.addContrastChangeListener(Runnable::run, first);
            try {
                // Both registrations are process-local. Leave the system profile untouched.
                if (typed.getCurrentModeType() != mode) {
                    throw new IllegalStateException("UI mode changed during listener registration");
                }
            } finally {
                typed.removeContrastChangeListener(first);
            }
            if (cycleTarget != null) {
                int targetBits = Float.floatToRawIntBits(cycleTarget);
                if (contrast == targetBits) {
                    throw new IllegalStateException("contrast target already active");
                }
                contrastStage("ready");
                try {
                    if (!changed.await(10, TimeUnit.SECONDS)
                            || callbackBits.get() != targetBits
                            || Float.floatToRawIntBits(typed.getContrast()) != targetBits) {
                        throw new IllegalStateException("contrast change was not delivered");
                    }
                    if (raw != null && (!raw.changed.await(10, TimeUnit.SECONDS) || raw.bits != targetBits || raw.error != null)) {
                        throw new IllegalStateException("raw callback was not delivered");
                    }
                    contrastStage("changed");
                    Thread.sleep(3000);
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                    throw new IllegalStateException("contrast cycle interrupted", e);
                }
            }
        } finally {
            typed.removeContrastChangeListener(second);
        }
        int finalConfiguration = context.getResources().getConfiguration().uiMode;
        result.putString("uimode", "package=" + context.getPackageName()
                + "|pid=" + pid + "|uid=" + uid + "|contextUid=" + contextUid
                + "|unlocked=" + user.isUserUnlocked() + "|sameManager=" + (named == typed)
                + "|configuration=" + configuration + "|mode=" + mode + "|night=" + night
                + "|contrastBits=" + Integer.toUnsignedLong(contrast)
                + "|firstCallbacks=" + firstCallbacks.get() + "|secondCallbacks=" + secondCallbacks.get()
                + "|finalConfiguration=" + finalConfiguration + "|finalMode=" + typed.getCurrentModeType()
                + "|finalNight=" + typed.getNightMode()
                + "|finalContrastBits=" + Integer.toUnsignedLong(Float.floatToRawIntBits(typed.getContrast()))
                + "|finalPid=" + Process.myPid() + "|finalUid=" + Process.myUid()
                + (cycleTarget == null ? "" : "|targetBits=" + Integer.toUnsignedLong(Float.floatToRawIntBits(cycleTarget))
                + "|callbackBits=" + Integer.toUnsignedLong(callbackBits.get()))
                + (raw == null ? "" : raw.report()));
        finish(Activity.RESULT_OK, result);
    }
}

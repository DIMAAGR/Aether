package org.example.services;

import android.accounts.AccountManager;
import android.app.*;
import android.app.admin.DevicePolicyManager;
import android.app.role.RoleManager;
import android.appwidget.AppWidgetManager;
import android.content.*;
import android.content.ComponentName;
import android.content.pm.*;
import android.content.pm.ComponentInfo;
import android.content.pm.PackageInfo;
import android.content.pm.PackageItemInfo;
import android.content.pm.PermissionInfo;
import android.content.pm.Signature;
import android.content.res.Configuration;
import android.hardware.*;
import android.hardware.biometrics.BiometricManager;
import android.hardware.camera2.CameraManager;
import android.hardware.display.DisplayManager;
import android.hardware.fingerprint.FingerprintManager;
import android.hardware.input.InputManager;
import android.hardware.usb.UsbManager;
import android.location.LocationManager;
import android.media.*;
import android.net.*;
import android.net.wifi.WifiManager;
import android.nfc.NfcAdapter;
import android.os.*;
import android.os.Process;
import android.print.PrintManager;
import android.provider.*;
import android.telecom.TelecomManager;
import android.telephony.TelephonyManager;
import android.util.Log;
import android.view.*;
import android.view.accessibility.*;
import android.view.autofill.AutofillManager;
import android.view.inputmethod.InputMethodManager;
import android.view.textclassifier.*;
import android.view.textservice.TextServicesManager;

import java.lang.reflect.Field;
import java.util.*;
import java.util.Arrays;

/**
 * Asks for every system service that Context names, and makes one harmless
 * call to those that ordinary apps use. The same APK runs on Android and on
 * Aether and prints one line per question, before the first window.
 */
public final class ServicesProbe extends Application {
    private interface Step {
        Object run() throws Exception;
    }

    private static void step(String name, Step step) {
        Object result;
        try {
            result = step.run();
        } catch (Throwable error) {
            Throwable cause = error;
            while (cause.getCause() != null) cause = cause.getCause();
            result = "threw " + cause.getClass().getSimpleName();
        }
        Log.i("ServicesProbe", name + "=" + result);
    }

    private <T> T get(Class<T> type) {
        return getSystemService(type);
    }

    @Override
    public void onCreate() {
        super.onCreate();
        TreeSet<String> names = new TreeSet<>();
        for (Field field : Context.class.getFields()) {
            if (!field.getName().endsWith("_SERVICE") || field.getType() != String.class) continue;
            try {
                names.add((String) field.get(null));
            } catch (IllegalAccessException error) {
                throw new AssertionError(error);
            }
        }
        for (String name : names) {
            step("service " + name, () -> {
                Object service = getSystemService(name);
                return service == null ? null : "present";
            });
        }
        step("accounts", () -> get(AccountManager.class).getAccounts().length);
        step("activity.memory", () -> {
            ActivityManager.MemoryInfo info = new ActivityManager.MemoryInfo();
            get(ActivityManager.class).getMemoryInfo(info);
            return info.totalMem > 0 && info.availMem > 0;
        });
        step("activity.class", () -> get(ActivityManager.class).getMemoryClass() > 0);
        step("activity.low ram", () -> get(ActivityManager.class).isLowRamDevice());
        step("activity.processes", () -> get(ActivityManager.class).getRunningAppProcesses().size());
        step("activity.tasks", () -> get(ActivityManager.class).getAppTasks().size());
        step("activity.services", () -> get(ActivityManager.class).getRunningServices(9).size());
        step("activity.exits", () ->
                get(ActivityManager.class).getHistoricalProcessExitReasons(null, 0, 1).size() >= 0);
        step("activity.background", () -> get(ActivityManager.class).isBackgroundRestricted());
        step("activity.monkey", () -> ActivityManager.isUserAMonkey());
        step("activity.state", () -> {
            ActivityManager.RunningAppProcessInfo info = new ActivityManager.RunningAppProcessInfo();
            ActivityManager.getMyMemoryState(info);
            return info.importance;
        });
        step("alarm.exact", () -> get(AlarmManager.class).canScheduleExactAlarms());
        step("alarm.next", () -> get(AlarmManager.class).getNextAlarmClock());
        step("appops.camera", () -> get(AppOpsManager.class).unsafeCheckOpNoThrow(
                AppOpsManager.OPSTR_CAMERA, android.os.Process.myUid(), getPackageName()));
        step("audio.music", () -> get(AudioManager.class).isMusicActive());
        step("audio.ringer", () -> get(AudioManager.class).getRingerMode());
        step("audio.volume", () -> {
            AudioManager audio = get(AudioManager.class);
            int volume = audio.getStreamVolume(AudioManager.STREAM_MUSIC);
            return volume >= 0 && volume <= audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC);
        });
        step("audio.focus", () -> {
            AudioManager audio = get(AudioManager.class);
            AudioFocusRequest request =
                    new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN).build();
            return audio.requestAudioFocus(request) + " " + audio.abandonAudioFocusRequest(request);
        });
        step("audio.outputs", () ->
                get(AudioManager.class).getDevices(AudioManager.GET_DEVICES_OUTPUTS).length > 0);
        step("audio.rate", () -> get(AudioManager.class).getProperty(
                AudioManager.PROPERTY_OUTPUT_SAMPLE_RATE) != null);
        step("audio.key", () -> {
            get(AudioManager.class).playSoundEffect(AudioManager.FX_KEY_CLICK);
            return "done";
        });
        step("autofill", () -> get(AutofillManager.class) == null
                ? null : get(AutofillManager.class).hasEnabledAutofillServices());
        step("battery.level", () -> {
            int level = get(BatteryManager.class)
                    .getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY);
            return level >= 0 && level <= 100;
        });
        step("battery.charging", () -> {
            get(BatteryManager.class).isCharging();
            return "done";
        });
        step("battery.sticky", () -> registerReceiver(null,
                new IntentFilter(Intent.ACTION_BATTERY_CHANGED)) != null);
        step("biometric", () -> get(BiometricManager.class)
                .canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_WEAK));
        step("fingerprint", () -> get(FingerprintManager.class) == null
                ? null : get(FingerprintManager.class).isHardwareDetected());
        step("camera", () -> get(CameraManager.class).getCameraIdList().length >= 0);
        step("captioning", () -> get(CaptioningManager.class).isEnabled());
        step("clipboard", () -> get(ClipboardManager.class).hasPrimaryClip());
        step("network.active", () -> get(ConnectivityManager.class).getActiveNetwork());
        step("network.info", () -> get(ConnectivityManager.class).getActiveNetworkInfo());
        step("network.metered", () -> {
            get(ConnectivityManager.class).isActiveNetworkMetered();
            return "done";
        });
        step("policy", () -> get(DevicePolicyManager.class).isDeviceOwnerApp(getPackageName()));
        step("policy.camera", () -> get(DevicePolicyManager.class).getCameraDisabled(null));
        step("display", () -> get(DisplayManager.class).getDisplays().length);
        step("download", () -> get(DownloadManager.class)
                .query(new DownloadManager.Query()).getCount());
        step("input.devices", () -> get(InputManager.class).getInputDeviceIds().length > 0);
        step("ime.list", () -> get(InputMethodManager.class).getEnabledInputMethodList().size() >= 0);
        step("ime.active", () -> get(InputMethodManager.class).isAcceptingText());
        step("ime.fullscreen", () -> get(InputMethodManager.class).isFullscreenMode());
        step("keyguard", () -> get(KeyguardManager.class).isKeyguardLocked());
        step("keyguard.secure", () -> get(KeyguardManager.class).isDeviceSecure());
        step("shortcuts", () -> get(ShortcutManager.class).getDynamicShortcuts().size());
        step("launcher", () -> get(LauncherApps.class)
                .getActivityList(getPackageName(), android.os.Process.myUserHandle()).size());
        step("locale", () -> get(LocaleManager.class).getApplicationLocales().size());
        step("location", () -> {
            get(LocationManager.class).isLocationEnabled();
            return "done";
        });
        step("location.providers", () -> get(LocationManager.class).getAllProviders().size() >= 0);
        step("notification.enabled", () ->
                get(NotificationManager.class).areNotificationsEnabled());
        step("notification.importance", () -> get(NotificationManager.class).getImportance());
        step("notification.filter", () ->
                get(NotificationManager.class).getCurrentInterruptionFilter());
        step("notification.policy", () ->
                get(NotificationManager.class).isNotificationPolicyAccessGranted());
        step("notification.active", () ->
                get(NotificationManager.class).getActiveNotifications().length);
        step("notification.full screen", () -> get(NotificationManager.class).canUseFullScreenIntent());
        step("nfc", () -> NfcAdapter.getDefaultAdapter(this));
        step("power", () -> get(PowerManager.class).isInteractive());
        step("power.exempt", () ->
                get(PowerManager.class).isIgnoringBatteryOptimizations(getPackageName()));
        step("print", () -> get(PrintManager.class).getPrintJobs().size());
        step("restrictions", () -> get(RestrictionsManager.class).getApplicationRestrictions().size());
        step("role", () -> get(RoleManager.class).isRoleAvailable(RoleManager.ROLE_BROWSER));
        step("role.held", () -> get(RoleManager.class).isRoleHeld(RoleManager.ROLE_BROWSER));
        step("search", () -> get(SearchManager.class).getSearchablesInGlobalSearch() != null);
        step("sensor.list", () -> get(SensorManager.class).getSensorList(Sensor.TYPE_ALL).size() >= 0);
        step("sensor.default", () -> {
            get(SensorManager.class).getDefaultSensor(Sensor.TYPE_ACCELEROMETER);
            return "done";
        });
        step("telecom", () -> {
            get(TelecomManager.class).getDefaultDialerPackage();
            return "done";
        });
        step("telephony.type", () -> get(TelephonyManager.class).getPhoneType() >= 0);
        step("telephony.country", () -> get(TelephonyManager.class).getNetworkCountryIso() != null);
        step("telephony.sim", () -> get(TelephonyManager.class).getSimState() >= 0);
        step("classifier", () -> get(TextClassificationManager.class).getTextClassifier() != null);
        step("classifier.language", () -> {
            get(TextClassificationManager.class).getTextClassifier().getMaxGenerateLinksTextLength();
            return "done";
        });
        step("spelling", () -> get(TextServicesManager.class).isSpellCheckerEnabled());
        step("ui mode", () -> get(UiModeManager.class).getCurrentModeType() + " "
                + get(UiModeManager.class).getNightMode() + " "
                + get(UiModeManager.class).getContrast());
        step("ui mode.app night", () -> {
            get(UiModeManager.class).setApplicationNightMode(UiModeManager.MODE_NIGHT_AUTO);
            return "done";
        });
        step("usb", () -> get(UsbManager.class).getDeviceList().size());
        step("usb.accessories", () -> get(UsbManager.class).getAccessoryList());
        step("user", () -> get(UserManager.class).isUserUnlocked() + " "
                + get(UserManager.class).isSystemUser() + " "
                + get(UserManager.class).getUserProfiles().size());
        step("user.name", () -> get(UserManager.class).isUserAGoat());
        step("user.restriction", () ->
                get(UserManager.class).hasUserRestriction(UserManager.DISALLOW_INSTALL_APPS));
        step("vibrator", () -> {
            Vibrator vibrator = get(VibratorManager.class).getDefaultVibrator();
            vibrator.hasAmplitudeControl();
            vibrator.vibrate(VibrationEffect.createOneShot(1, 1));
            return "done";
        });
        step("vibrator.old", () -> {
            get(Vibrator.class).hasVibrator();
            return "done";
        });
        step("wallpaper", () -> get(WallpaperManager.class).isWallpaperSupported());
        step("wallpaper.colors", () -> {
            get(WallpaperManager.class).getWallpaperColors(WallpaperManager.FLAG_SYSTEM);
            return "done";
        });
        step("widgets", () -> AppWidgetManager.getInstance(this).isRequestPinAppWidgetSupported());
        step("wifi", () -> get(WifiManager.class).isWifiEnabled());
        step("packages.installer", () -> getPackageManager().getInstallSourceInfo(getPackageName()) != null);
        step("packages.can install", () -> getPackageManager().canRequestPackageInstalls());
        step("packages.touch", () -> getPackageManager().hasSystemFeature("android.hardware.touchscreen"));
        step("packages.query", () -> getPackageManager().queryIntentActivities(
                new Intent(Intent.ACTION_VIEW, Uri.parse("https://example.org")), 0).size() >= 0);
        step("packages.self", () -> getPackageManager().getPackageInfo(getPackageName(),
                PackageManager.GET_SIGNING_CERTIFICATES | PackageManager.GET_ACTIVITIES).versionName);
        for (int part : new int[] {PackageManager.GET_ACTIVITIES, PackageManager.GET_RECEIVERS,
                PackageManager.GET_SERVICES, PackageManager.GET_PROVIDERS,
                PackageManager.GET_ACTIVITIES | PackageManager.GET_SERVICES
                        | PackageManager.GET_META_DATA | PackageManager.MATCH_DISABLED_COMPONENTS}) {
            step("packages.parts " + Integer.toHexString(part), () -> {
                PackageInfo info = getPackageManager().getPackageInfo(getPackageName(), part);
                return names(info.activities) + names(info.receivers) + names(info.services)
                        + names(info.providers) + names(info.permissions);
            });
        }
        step("packages.permissions", () -> {
            PackageInfo info = getPackageManager().getPackageInfo(getPackageName(),
                    PackageManager.GET_PERMISSIONS);
            return Arrays.toString(info.requestedPermissions)
                    + Arrays.toString(info.requestedPermissionsFlags) + names(info.permissions);
        });
        step("packages.signature", () -> {
            PackageInfo info = getPackageManager().getPackageInfo(getPackageName(),
                    PackageManager.GET_SIGNATURES | PackageManager.GET_SIGNING_CERTIFICATES);
            Signature[] now = info.signingInfo.getApkContentsSigners();
            return Integer.toHexString(info.signatures[0].hashCode()) + " " + now.length + " "
                    + now[0].equals(info.signatures[0]) + " "
                    + info.signingInfo.hasPastSigningCertificates() + " "
                    + info.signingInfo.hasMultipleSigners() + " "
                    + info.signingInfo.getSchemeVersion() + " "
                    + (info.signingInfo.getPublicKeys() == null ? "null" : "keys");
        });
        step("packages.uid", () -> getPackageManager().getPackageUid(getPackageName(), 0)
                == Process.myUid());
        step("packages.uid missing", () -> getPackageManager().getPackageUid("no.such.app", 0));
        step("packages.target", () -> getPackageManager().getTargetSdkVersion(getPackageName()));
        step("packages.target missing", () -> getPackageManager().getTargetSdkVersion("no.such.app"));
        step("packages.instant", () -> getPackageManager().isInstantApp());
        step("packages.state", () -> getPackageManager()
                .getApplicationEnabledSetting(getPackageName()));
        step("packages.state missing", () -> getPackageManager()
                .getApplicationEnabledSetting("no.such.app"));
        step("packages.installer missing", () -> getPackageManager()
                .getInstallerPackageName("no.such.app"));
        step("packages.source missing", () -> getPackageManager()
                .getInstallSourceInfo("no.such.app"));
        step("packages.receiver", () -> getPackageManager().getReceiverInfo(
                new ComponentName(this, "org.example.services.NoReceiver"), 0).exported);
        step("packages.receiver missing", () -> getPackageManager().getReceiverInfo(
                new ComponentName(this, "org.example.services.Nothing"), 0));
        step("packages.missing", () -> getPackageManager().getPackageInfo("no.such.app", 0));
        step("settings.write", () -> Settings.System.canWrite(this));
        step("settings.overlay", () -> Settings.canDrawOverlays(this));
        step("settings.android id", () ->
                Settings.Secure.getString(getContentResolver(), Settings.Secure.ANDROID_ID).length());
        step("settings.name", () ->
                Settings.Global.getString(getContentResolver(), Settings.Global.DEVICE_NAME) != null);
        step("settings.brightness", () ->
                Settings.System.getInt(getContentResolver(), Settings.System.SCREEN_BRIGHTNESS) >= 0);
        step("settings.24 hours", () -> {
            android.text.format.DateFormat.is24HourFormat(this);
            return "done";
        });
        step("settings.animations", () -> Settings.Global.getFloat(
                getContentResolver(), Settings.Global.ANIMATOR_DURATION_SCALE, 1f) >= 0);
        step("settings.airplane", () -> Settings.Global.getInt(
                getContentResolver(), Settings.Global.AIRPLANE_MODE_ON, 0) >= 0);
        step("ringtone", () -> RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM));
        step("ringtone.actual", () -> {
            RingtoneManager.getActualDefaultRingtoneUri(this, RingtoneManager.TYPE_ALARM);
            return "done";
        });
        step("ringtone.play", () -> RingtoneManager.getRingtone(
                this, RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM)) != null);
        step("media.images", () -> getContentResolver().query(
                MediaStore.Images.Media.EXTERNAL_CONTENT_URI, null, null, null, null).getCount() >= 0);
        step("media.audio", () -> getContentResolver().query(
                MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, null, null, null, null).getCount() >= 0);
        step("media.version", () -> MediaStore.getVersion(this) != null);
        step("calendar", () -> getContentResolver().query(
                CalendarContract.Calendars.CONTENT_URI, null, null, null, null));
        step("contacts", () -> getContentResolver().query(
                ContactsContract.Contacts.CONTENT_URI, null, null, null, null));
        step("provider.missing", () -> getContentResolver().query(
                Uri.parse("content://no.such.provider/x"), null, null, null, null));
        step("job", () -> get(android.app.job.JobScheduler.class).getAllPendingJobs().size());
        step("start missing", () -> {
            startActivity(new Intent("no.such.action").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            return "started";
        });
        step("build", () -> Build.VERSION.SDK_INT + " " + Build.SUPPORTED_ABIS[0]);
        step("locale.default", () -> Locale.getDefault() != null);
        step("time zone", () -> TimeZone.getDefault().getID().length() > 0);
        Log.i("ServicesProbe", "end=done");
    }

    /** Class names with what the parcel says about each, or nothing. */
    private static String names(PackageItemInfo[] items) {
        if (items == null) {
            return "-";
        }
        StringBuilder all = new StringBuilder("[");
        for (PackageItemInfo item : items) {
            all.append(item.name.substring(item.name.lastIndexOf('.') + 1));
            if (item instanceof ComponentInfo) {
                ComponentInfo component = (ComponentInfo) item;
                all.append(component.enabled ? " on" : " off")
                        .append(component.exported ? " exported " : " private ")
                        .append(component.applicationInfo.packageName.length())
                        .append(item.metaData == null ? "" : item.metaData.keySet().toString());
            } else if (item instanceof PermissionInfo) {
                PermissionInfo permission = (PermissionInfo) item;
                all.append(' ').append(permission.protectionLevel).append(' ')
                        .append(Integer.toHexString(permission.flags));
            }
            all.append(';');
        }
        return all.append(']').toString();
    }
}

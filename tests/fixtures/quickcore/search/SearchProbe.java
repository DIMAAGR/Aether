package dev.aether.probes.search;

import android.app.Activity;
import android.app.Instrumentation;
import android.app.SearchManager;
import android.app.SearchableInfo;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.os.Bundle;
import android.os.Process;
import android.os.SystemClock;
import android.os.UserManager;
import java.util.Set;
import java.util.TreeSet;

/** Query own search metadata in an ordinary app process, without opening an Activity. */
public final class SearchProbe extends Instrumentation {
    private static final String PACKAGE = "dev.aether.probes.search";
    private static final String SEARCHABLE = "android.app.searchable";
    private static final String DEFAULT_SEARCHABLE = "android.app.default_searchable";
    private static final String HINT = "Own search metadata";
    private static final int MAX_ATTEMPTS = 20;

    // Declared components only; none is started by this probe.
    public static final class PlainActivity extends Activity {}
    public static final class SearchWithoutMetadataActivity extends Activity {}
    public static final class SearchableActivity extends Activity {}
    public static final class DefaultSearchActivity extends Activity {}

    private static boolean lacksSearchMetadata(Bundle metadata) {
        return metadata == null || (!metadata.containsKey(SEARCHABLE)
                && !metadata.containsKey(DEFAULT_SEARCHABLE));
    }

    private static ActivityInfo declared(PackageManager pm, ComponentName component)
            throws PackageManager.NameNotFoundException {
        return pm.getActivityInfo(component, PackageManager.GET_META_DATA);
    }

    private static boolean privateEnabled(ActivityInfo info, ComponentName component) {
        return info.enabled && !info.exported && component.getPackageName().equals(info.packageName)
                && component.getClassName().equals(info.name);
    }

    private static boolean missing(PackageManager pm, ComponentName component) {
        try {
            declared(pm, component);
            return false;
        } catch (PackageManager.NameNotFoundException expected) {
            return true;
        }
    }

    private static boolean correctInfo(Context context, SearchableInfo result,
            ComponentName expected) {
        return result != null && expected.equals(result.getSearchActivity())
                && result.getHintId() != 0 && HINT.equals(context.getString(result.getHintId()))
                && result.getSuggestAuthority() == null && !result.shouldIncludeInGlobalSearch();
    }

    @Override public void onCreate(Bundle arguments) {
        start();
    }

    @Override public void onStart() {
        Context context = getTargetContext();
        PackageManager pm = context.getPackageManager();
        Bundle result = new Bundle();
        int uid = Process.myUid();
        int pid = Process.myPid();
        int contextUid = context.getApplicationInfo().uid;
        UserManager user = context.getSystemService(UserManager.class);
        boolean unlocked = user != null && user.isUserUnlocked();
        SearchManager named = (SearchManager) context.getSystemService(Context.SEARCH_SERVICE);
        SearchManager typed = context.getSystemService(SearchManager.class);
        boolean sameManager = named != null && named == typed;
        if (!PACKAGE.equals(context.getPackageName()) || uid != contextUid
                || uid < 10000 || uid >= 20000 || !unlocked || !sameManager) {
            result.putString("search", "setup_failed|pid=" + pid + "|uid=" + uid
                    + "|contextUid=" + contextUid + "|unlocked=" + unlocked
                    + "|sameManager=" + sameManager);
            finish(Activity.RESULT_CANCELED, result);
            return;
        }

        ComponentName plain = new ComponentName(context, PlainActivity.class);
        ComponentName noMetadata = new ComponentName(context, SearchWithoutMetadataActivity.class);
        ComponentName searchable = new ComponentName(context, SearchableActivity.class);
        ComponentName reference = new ComponentName(context, DefaultSearchActivity.class);
        ComponentName absent = new ComponentName(PACKAGE, PACKAGE + ".MissingActivity");
        ComponentName foreign = new ComponentName(PACKAGE + ".uninstalled",
                PACKAGE + ".uninstalled.MissingActivity");

        try {
            ActivityInfo plainInfo = declared(pm, plain);
            ActivityInfo noMetadataInfo = declared(pm, noMetadata);
            ActivityInfo positiveInfo = declared(pm, searchable);
            ActivityInfo referenceInfo = declared(pm, reference);
            boolean applicationMetadataAbsent = lacksSearchMetadata(
                    pm.getApplicationInfo(PACKAGE, PackageManager.GET_META_DATA).metaData);
            boolean plainDeclared = privateEnabled(plainInfo, plain)
                    && lacksSearchMetadata(plainInfo.metaData);
            boolean noMetadataDeclared = privateEnabled(noMetadataInfo, noMetadata)
                    && lacksSearchMetadata(noMetadataInfo.metaData);
            boolean positiveDeclared = privateEnabled(positiveInfo, searchable)
                    && positiveInfo.metaData != null && positiveInfo.metaData.getInt(SEARCHABLE) != 0;
            boolean referenceDeclared = privateEnabled(referenceInfo, reference)
                    && referenceInfo.metaData != null && (".SearchProbe$SearchableActivity").equals(
                            referenceInfo.metaData.getString(DEFAULT_SEARCHABLE));

            Set<String> searchActions = new TreeSet<>();
            Intent intent = new Intent(Intent.ACTION_SEARCH).setPackage(PACKAGE);
            for (ResolveInfo info : pm.queryIntentActivities(intent, PackageManager.GET_META_DATA)) {
                searchActions.add(info.activityInfo.name);
            }
            boolean actionsMatch = searchActions.equals(Set.of(
                    noMetadata.getClassName(), searchable.getClassName()));
            boolean absentNotFound = missing(pm, absent);
            boolean foreignNotFound = missing(pm, foreign);

            boolean plainBefore = named.getSearchableInfo(plain) == null;
            boolean noMetadataBefore = named.getSearchableInfo(noMetadata) == null;
            boolean absentBefore = named.getSearchableInfo(absent) == null;
            boolean nullBefore = named.getSearchableInfo(null) == null;
            boolean foreignBefore = named.getSearchableInfo(foreign) == null;

            // PackageMonitor may invalidate an existing per-user search map
            // after install. Report the first answer and bounded readiness wait.
            SearchableInfo positive = named.getSearchableInfo(searchable);
            boolean firstPositive = positive != null;
            int attempts = 1;
            while (positive == null && attempts < MAX_ATTEMPTS) {
                SystemClock.sleep(100);
                positive = named.getSearchableInfo(searchable);
                attempts++;
            }
            boolean positiveMatch = correctInfo(context, positive, searchable);
            boolean referenceMatch = correctInfo(context, named.getSearchableInfo(reference), searchable);
            boolean positiveRepeated = correctInfo(context, typed.getSearchableInfo(searchable), searchable);

            boolean plainAfter = named.getSearchableInfo(plain) == null;
            boolean noMetadataAfter = named.getSearchableInfo(noMetadata) == null;
            boolean absentAfter = named.getSearchableInfo(absent) == null;
            boolean nullAfter = named.getSearchableInfo(null) == null;
            boolean foreignAfter = named.getSearchableInfo(foreign) == null;
            result.putString("search", "package=" + PACKAGE + "|pid=" + pid + "|uid=" + uid
                    + "|contextUid=" + contextUid + "|unlocked=" + unlocked + "|sameManager=" + sameManager
                    + "|applicationMetadataAbsent=" + applicationMetadataAbsent
                    + "|plainDeclared=" + plainDeclared + "|noMetadataDeclared=" + noMetadataDeclared
                    + "|positiveDeclared=" + positiveDeclared + "|referenceDeclared=" + referenceDeclared
                    + "|actionsMatch=" + actionsMatch + "|absentNotFound=" + absentNotFound
                    + "|foreignNotFound=" + foreignNotFound
                    + "|plainBefore=" + plainBefore + "|noMetadataBefore=" + noMetadataBefore
                    + "|absentBefore=" + absentBefore + "|nullBefore=" + nullBefore + "|foreignBefore=" + foreignBefore
                    + "|firstPositive=" + firstPositive + "|attempts=" + attempts
                    + "|positiveMatch=" + positiveMatch + "|referenceMatch=" + referenceMatch
                    + "|positiveRepeated=" + positiveRepeated + "|plainAfter=" + plainAfter
                    + "|noMetadataAfter=" + noMetadataAfter + "|absentAfter=" + absentAfter
                    + "|nullAfter=" + nullAfter + "|foreignAfter=" + foreignAfter
                    + "|finalPid=" + Process.myPid() + "|finalUid=" + Process.myUid());
            finish(Activity.RESULT_OK, result);
        } catch (PackageManager.NameNotFoundException unexpected) {
            result.putString("search", "declared_component_missing");
            finish(Activity.RESULT_CANCELED, result);
        }
    }
}

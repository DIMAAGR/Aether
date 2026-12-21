package dev.aether.activityprobe;

import android.app.Activity;
import android.app.appsearch.AppSearchBatchResult;
import android.app.appsearch.AppSearchManager;
import android.app.appsearch.AppSearchResult;
import android.app.appsearch.AppSearchSchema;
import android.app.appsearch.AppSearchSession;
import android.app.appsearch.BatchResultCallback;
import android.app.appsearch.GenericDocument;
import android.app.appsearch.GetByDocumentIdRequest;
import android.app.appsearch.GetSchemaResponse;
import android.app.appsearch.PutDocumentsRequest;
import android.app.appsearch.RemoveByDocumentIdRequest;
import android.app.appsearch.ReportUsageRequest;
import android.app.appsearch.SearchResult;
import android.app.appsearch.SearchResults;
import android.app.appsearch.SearchSpec;
import android.app.appsearch.SetSchemaRequest;
import android.app.appsearch.SetSchemaResponse;
import android.content.Intent;
import android.content.SharedPreferences;
import android.os.Bundle;
import android.util.Log;
import java.util.List;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;

public final class ProbeActivity extends Activity {
    private static final String TAG = "AetherAppSearchProbe";
    private static final String DB = "owned-appsearch-probe";
    private static final String NAMESPACE = "owned";
    private static final String ID = "one";
    private static final String SCHEMA = "Note";
    private static final Executor DIRECT = Runnable::run;
    private boolean started;

    private void event(String name) { Log.i(ProbeApplication.TAG, name); }

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        Intent intent = getIntent();
        boolean contextMatches = getApplication() instanceof ProbeApplication
                && getApplicationContext() == getApplication();
        if (!contextMatches) throw new AssertionError("application context");
        event("create action=" + intent.getAction() + " data=" + intent.getDataString()
                + " value=" + intent.getStringExtra("probe") + " context=" + contextMatches);
    }

    @Override protected void onStart() { super.onStart(); event("start"); }

    @Override protected void onResume() {
        super.onResume();
        event("resume");
        if (started) throw new IllegalStateException("unexpected second resume");
        started = true;
        new Thread(() -> {
            try {
                exercise();
            } catch (Exception error) {
                Log.e(TAG, "failed", error);
            } finally {
                runOnUiThread(this::finish);
            }
        }, "appsearch-probe").start();
    }

    @Override protected void onPause() { super.onPause(); event("pause"); }
    @Override protected void onStop() { super.onStop(); event("stop"); }
    @Override protected void onDestroy() { super.onDestroy(); event("destroy finishing=" + isFinishing()); }

    private static void require(boolean condition, String why) {
        if (!condition) throw new IllegalStateException(why);
    }

    private static <T> T await(Consumer<Consumer<AppSearchResult<T>>> call) throws Exception {
        CompletableFuture<AppSearchResult<T>> future = new CompletableFuture<>();
        call.accept(future::complete);
        AppSearchResult<T> result = future.get(4, TimeUnit.SECONDS);
        require(result.isSuccess(), "AppSearch status " + result.getResultCode());
        return result.getResultValue();
    }

    private static <T> AppSearchBatchResult<String, T> batch(
            Consumer<BatchResultCallback<String, T>> call) throws Exception {
        CompletableFuture<AppSearchBatchResult<String, T>> future = new CompletableFuture<>();
        call.accept(new BatchResultCallback<String, T>() {
            @Override public void onResult(AppSearchBatchResult<String, T> result) { future.complete(result); }
            @Override public void onSystemError(Throwable error) { future.completeExceptionally(error); }
        });
        return future.get(4, TimeUnit.SECONDS);
    }

    private static AppSearchSchema schema() {
        return new AppSearchSchema.Builder(SCHEMA)
                .addProperty(new AppSearchSchema.StringPropertyConfig.Builder("text")
                    .setCardinality(AppSearchSchema.PropertyConfig.CARDINALITY_REQUIRED)
                    .setIndexingType(AppSearchSchema.StringPropertyConfig.INDEXING_TYPE_PREFIXES)
                    .setTokenizerType(AppSearchSchema.StringPropertyConfig.TOKENIZER_TYPE_PLAIN)
                    .build()).build();
    }

    private static boolean matches(GenericDocument doc) {
        return doc != null && NAMESPACE.equals(doc.getNamespace()) && ID.equals(doc.getId())
                && SCHEMA.equals(doc.getSchemaType()) && "alpha beta".equals(doc.getPropertyString("text"));
    }

    private void exercise() throws Exception {
        SharedPreferences state = getSharedPreferences("appsearch-probe-phase", MODE_PRIVATE);
        int phase = state.getInt("phase", 0);
        require(phase >= 0 && phase <= 2, "unexpected fixture phase");
        AppSearchManager manager = getSystemService(AppSearchManager.class);
        require(manager != null, "AppSearch manager absent");
        try (AppSearchSession session = await(callback -> manager.createSearchSession(
                new AppSearchManager.SearchContext.Builder(DB).build(), DIRECT, callback))) {
            if (phase == 0) {
                ProbeActivity.<SetSchemaResponse>await(callback -> session.setSchema(
                        new SetSchemaRequest.Builder().addSchemas(schema()).build(), DIRECT, DIRECT, callback));
                GenericDocument doc = new GenericDocument.Builder<>(NAMESPACE, ID, SCHEMA)
                        .setPropertyString("text", "alpha beta").build();
                AppSearchBatchResult<String, Void> put = batch(callback -> session.put(
                        new PutDocumentsRequest.Builder().addGenericDocuments(doc).build(), DIRECT, callback));
                require(put.isSuccess() && put.getSuccesses().keySet().equals(Set.of(ID)), "put");
            }
            GetSchemaResponse actual = await(callback -> session.getSchema(DIRECT, callback));
            require(actual.getSchemas().equals(Set.of(schema())), "schema");
            AppSearchBatchResult<String, GenericDocument> get = batch(callback -> session.getByDocumentId(
                    new GetByDocumentIdRequest.Builder(NAMESPACE).addIds(ID, "missing").build(), DIRECT, callback));
            require(!get.isSuccess() && get.getAll().keySet().equals(Set.of(ID, "missing"))
                    && get.getFailures().get("missing").getResultCode() == AppSearchResult.RESULT_NOT_FOUND, "get missing");
            boolean present = phase < 2;
            if (present) {
                require(get.getSuccesses().keySet().equals(Set.of(ID)) && matches(get.getSuccesses().get(ID)), "get content");
            } else {
                require(get.getSuccesses().isEmpty()
                        && get.getFailures().get(ID).getResultCode() == AppSearchResult.RESULT_NOT_FOUND, "removed content");
            }
            SearchSpec spec = new SearchSpec.Builder().setTermMatch(SearchSpec.TERM_MATCH_PREFIX)
                    .addFilterSchemas(SCHEMA).addFilterNamespaces(NAMESPACE).build();
            try (SearchResults results = session.search("alph", spec)) {
                List<SearchResult> hits = await(callback -> results.getNextPage(DIRECT, callback));
                if (present) {
                    require(hits.size() == 1 && getPackageName().equals(hits.get(0).getPackageName())
                            && DB.equals(hits.get(0).getDatabaseName())
                            && matches(hits.get(0).getGenericDocument()), "search content");
                    List<SearchResult> eof = await(callback -> results.getNextPage(DIRECT, callback));
                    require(eof.isEmpty(), "search EOF");
                } else {
                    require(hits.isEmpty(), "search after remove");
                }
            }
            if (phase == 0) {
                ProbeActivity.<Void>await(callback -> session.reportUsage(
                        new ReportUsageRequest.Builder(NAMESPACE, ID).build(), DIRECT, callback));
            } else if (phase == 1) {
                AppSearchBatchResult<String, Void> remove = batch(callback -> session.remove(
                        new RemoveByDocumentIdRequest.Builder(NAMESPACE).addIds(ID).build(), DIRECT, callback));
                require(remove.isSuccess() && remove.getSuccesses().keySet().equals(Set.of(ID)), "remove");
            }
        }
        require(state.edit().putInt("phase", phase+1).commit(), "phase persistence");
        Log.i(TAG, "phase=" + phase + " schema=1 documents=" + (phase < 2 ? 1 : 0)
                + " hits=" + (phase < 2 ? 1 : 0) + " usage=" + (phase == 0 ? 1 : 0)
                + " removed=" + (phase == 1 ? 1 : 0));
    }
}

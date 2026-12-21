package dev.aether.probes.appsearch;

import android.app.Activity;
import android.app.Instrumentation;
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
import android.content.Context;
import android.os.Bundle;
import android.os.Process;
import android.os.UserManager;
import java.util.List;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;

public final class AppSearchProbe extends Instrumentation {
    private static final String PACKAGE = "dev.aether.probes.appsearch";
    private static final String DB = "owned-probe";
    private static final String SCHEMA = "Note";
    private static final Executor DIRECT = Runnable::run;
    private String phase;

    @Override public void onCreate(Bundle arguments) {
        phase = arguments.getString("phase", "");
        start();
    }

    private static void require(boolean condition, String description) {
        if (!condition) throw new IllegalStateException(description);
    }

    private static <T> T await(Consumer<Consumer<AppSearchResult<T>>> call) throws Exception {
        CompletableFuture<AppSearchResult<T>> future = new CompletableFuture<>();
        call.accept(future::complete);
        AppSearchResult<T> result = future.get(15, TimeUnit.SECONDS);
        require(result.isSuccess(), "AppSearch result " + result.getResultCode());
        return result.getResultValue();
    }

    private static <T> AppSearchBatchResult<String, T> batch(
            Consumer<BatchResultCallback<String, T>> call) throws Exception {
        CompletableFuture<AppSearchBatchResult<String, T>> future = new CompletableFuture<>();
        call.accept(new BatchResultCallback<String, T>() {
            @Override public void onResult(AppSearchBatchResult<String, T> result) {
                future.complete(result);
            }
            @Override public void onSystemError(Throwable error) {
                future.completeExceptionally(error);
            }
        });
        return future.get(15, TimeUnit.SECONDS);
    }

    private static AppSearchSchema schema() {
        return new AppSearchSchema.Builder(SCHEMA)
                .addProperty(new AppSearchSchema.StringPropertyConfig.Builder("text")
                    .setCardinality(AppSearchSchema.PropertyConfig.CARDINALITY_REQUIRED)
                    .setIndexingType(AppSearchSchema.StringPropertyConfig.INDEXING_TYPE_PREFIXES)
                    .setTokenizerType(AppSearchSchema.StringPropertyConfig.TOKENIZER_TYPE_PLAIN)
                    .build()).build();
    }

    private static GenericDocument document(String namespace, String id, String text) {
        return new GenericDocument.Builder<>(namespace, id, SCHEMA)
                .setPropertyString("text", text).build();
    }

    private static boolean matches(GenericDocument document, String namespace, String id, String text) {
        return document != null && namespace.equals(document.getNamespace())
                && id.equals(document.getId()) && SCHEMA.equals(document.getSchemaType())
                && text.equals(document.getPropertyString("text"));
    }

    private static void checkGet(AppSearchSession session, String namespace, String id,
            String text, boolean present) throws Exception {
        AppSearchBatchResult<String, GenericDocument> result = batch(callback ->
                session.getByDocumentId(new GetByDocumentIdRequest.Builder(namespace)
                    .addIds(id, "missing").build(), DIRECT, callback));
        require(!result.isSuccess() && result.getAll().keySet().equals(Set.of(id, "missing")),
                "unexpected get identities");
        require(result.getFailures().get("missing").getResultCode() == AppSearchResult.RESULT_NOT_FOUND,
                "missing document was not refused");
        if (present) {
            require(result.getSuccesses().keySet().equals(Set.of(id))
                    && matches(result.getSuccesses().get(id), namespace, id, text), "get content");
        } else {
            require(result.getSuccesses().isEmpty()
                    && result.getFailures().get(id).getResultCode() == AppSearchResult.RESULT_NOT_FOUND,
                    "removed document remains");
        }
    }

    private static void checkSearch(AppSearchSession session, boolean present) throws Exception {
        SearchSpec spec = new SearchSpec.Builder().setTermMatch(SearchSpec.TERM_MATCH_PREFIX)
                .addFilterSchemas(SCHEMA).addFilterNamespaces("owned").setResultCountPerPage(1).build();
        try (SearchResults results = session.search("alph", spec)) {
            List<SearchResult> first = await(callback -> results.getNextPage(DIRECT, callback));
            if (present) {
                require(first.size() == 1, "unexpected first page");
                SearchResult hit = first.get(0);
                require(PACKAGE.equals(hit.getPackageName()) && DB.equals(hit.getDatabaseName())
                        && matches(hit.getGenericDocument(), "owned", "one", "alpha beta"), "search content");
                List<SearchResult> end = await(callback -> results.getNextPage(DIRECT, callback));
                require(end.isEmpty(), "search returned extra document");
            } else {
                require(first.isEmpty(), "search found a removed document");
            }
        }
    }

    private static void remove(AppSearchSession session, String namespace, String id) throws Exception {
        AppSearchBatchResult<String, Void> result = batch(callback -> session.remove(
                new RemoveByDocumentIdRequest.Builder(namespace).addIds(id).build(), DIRECT, callback));
        require(result.isSuccess() && result.getSuccesses().keySet().equals(Set.of(id)), "remove failed");
    }

    @Override public void onStart() {
        Bundle report = new Bundle();
        try {
            Context context = getTargetContext();
            int uid = Process.myUid();
            int pid = Process.myPid();
            require(PACKAGE.equals(context.getPackageName()) && uid == context.getApplicationInfo().uid
                    && uid >= 10000 && uid < 20000 && pid > 0
                    && context.getSystemService(UserManager.class).isUserUnlocked(), "identity");
            require(Set.of("write", "reopen", "empty").contains(phase), "unknown phase");
            AppSearchManager manager = context.getSystemService(AppSearchManager.class);
            require(manager != null, "missing manager");
            try (AppSearchSession session = await(callback -> manager.createSearchSession(
                    new AppSearchManager.SearchContext.Builder(DB).build(), DIRECT, callback))) {
                if (phase.equals("write")) {
                    AppSearchSchema schema = schema();
                    AppSearchProbe.<SetSchemaResponse>await(callback -> session.setSchema(new SetSchemaRequest.Builder().addSchemas(schema).build(),
                            DIRECT, DIRECT, callback));
                    AppSearchBatchResult<String, Void> put = batch(callback -> session.put(
                            new PutDocumentsRequest.Builder().addGenericDocuments(
                                document("owned", "one", "alpha beta"),
                                document("other", "two", "alpha gamma")).build(), DIRECT, callback));
                    require(put.isSuccess() && put.getSuccesses().keySet().equals(Set.of("one", "two")), "put failed");
                }
                GetSchemaResponse current = await(callback -> session.getSchema(DIRECT, callback));
                require(current.getSchemas().equals(Set.of(schema())), "schema differs");
                boolean present = !phase.equals("empty");
                checkGet(session, "owned", "one", "alpha beta", present);
                checkGet(session, "other", "two", "alpha gamma", present);
                checkSearch(session, present);
                if (phase.equals("write")) {
                    AppSearchProbe.<Void>await(callback -> session.reportUsage(new ReportUsageRequest.Builder("owned", "one")
                        .build(), DIRECT, callback));
                } else if (phase.equals("reopen")) {
                    remove(session, "owned", "one");
                    remove(session, "other", "two");
                }
            }
            report.putString("appsearch", "phase=" + phase + "|package=" + PACKAGE + "|pid=" + pid
                    + "|uid=" + uid + "|schema=1|documents=" + (phase.equals("empty") ? 0 : 2)
                    + "|hits=" + (phase.equals("empty") ? 0 : 1)
                    + "|missing=2|usage=" + (phase.equals("write") ? 1 : 0)
                    + "|removed=" + (phase.equals("reopen") ? 2 : 0));
            finish(Activity.RESULT_OK, report);
        } catch (Exception error) {
            report.putString("appsearch", "failed=" + error);
            finish(Activity.RESULT_CANCELED, report);
        }
    }
}

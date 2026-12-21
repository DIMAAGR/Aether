package dev.aether.probes.textclassification;

import android.app.Activity;
import android.app.Instrumentation;
import android.content.Context;
import android.os.Bundle;
import android.os.Process;
import android.view.textclassifier.TextClassification;
import android.view.textclassifier.TextClassificationContext;
import android.view.textclassifier.TextClassificationManager;
import android.view.textclassifier.TextClassifier;
import android.view.textclassifier.TextLinks;
import android.view.textclassifier.TextSelection;

/** Exercise only the public NO_OP override of the own manager and session. */
public final class TextClassificationProbe extends Instrumentation {
    private static final String PACKAGE = "dev.aether.probes.textclassification";
    private static final String TEXT = "alpha beta";

    @Override public void onCreate(Bundle arguments) {
        super.onCreate(arguments);
        start();
    }

    private static void require(boolean condition, String label) {
        if (!condition) throw new IllegalStateException(label);
    }

    private static void verify(TextClassifier classifier) {
        TextSelection selection = classifier.suggestSelection(new TextSelection.Request.Builder(TEXT, 0, 5).build());
        require(selection.getSelectionStartIndex() == 0 && selection.getSelectionEndIndex() == 5
                && selection.getEntityCount() == 0, "selection");
        TextClassification classification = classifier.classifyText(new TextClassification.Request.Builder(TEXT, 0, 5).build());
        require(classification.getEntityCount() == 0 && classification.getActions().isEmpty(), "classification");
        TextLinks links = classifier.generateLinks(new TextLinks.Request.Builder(TEXT).build());
        require(TEXT.contentEquals(links.getText()) && links.getLinks().isEmpty(), "links");
    }

    @Override public void onStart() {
        Bundle result = new Bundle();
        try {
            Context context = getTargetContext();
            int pid = Process.myPid(), uid = Process.myUid();
            require(PACKAGE.equals(context.getPackageName()) && context.getApplicationInfo().uid == uid, "identity");
            TextClassificationManager manager = context.getSystemService(TextClassificationManager.class);
            require(manager != null && manager == context.getSystemService(Context.TEXT_CLASSIFICATION_SERVICE), "manager");
            TextClassifier original = manager.getTextClassifier();
            require(original != null, "default classifier");
            boolean defaultNoOp = original == TextClassifier.NO_OP;
            manager.setTextClassifier(TextClassifier.NO_OP);
            TextClassifier first = null, second = null;
            try {
                require(manager.getTextClassifier() == TextClassifier.NO_OP, "override");
                verify(manager.getTextClassifier());
                TextClassificationContext owner = new TextClassificationContext.Builder(PACKAGE,
                        TextClassifier.WIDGET_TYPE_EDITTEXT).build();
                first = manager.createTextClassificationSession(owner);
                second = manager.createTextClassificationSession(owner);
                require(first != second && first != TextClassifier.NO_OP && !first.isDestroyed() && !second.isDestroyed(), "sessions");
                verify(first);
                first.destroy();
                first.destroy();
                require(first.isDestroyed(), "destroyed");
                boolean refused = false;
                try { first.suggestSelection(new TextSelection.Request.Builder(TEXT, 0, 5).build()); }
                catch (IllegalStateException expected) { refused = true; }
                require(refused && !second.isDestroyed(), "retirement");
                verify(second);
                require(manager.getTextClassifier() == TextClassifier.NO_OP, "manager survived");
            } finally {
                if (first != null) first.destroy();
                if (second != null) second.destroy();
                manager.setTextClassifier(null);
            }
            TextClassifier restored = manager.getTextClassifier();
            require(restored != null && (restored == TextClassifier.NO_OP) == defaultNoOp, "restore");
            require(Process.myPid() == pid && Process.myUid() == uid, "final identity");
            result.putString("classification", "package=" + PACKAGE + "|pid=" + pid + "|uid=" + uid
                    + "|contextUid=" + context.getApplicationInfo().uid + "|defaultNoOp=" + defaultNoOp
                    + "|override=true|selection=true|classification=true|links=true|destroy=true|refused=true|survivor=true|restored=true");
            finish(Activity.RESULT_OK, result);
        } catch (Throwable error) {
            result.putString("failure", error.toString());
            finish(Activity.RESULT_CANCELED, result);
        }
    }
}

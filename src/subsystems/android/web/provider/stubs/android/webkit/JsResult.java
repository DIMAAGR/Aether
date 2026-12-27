package android.webkit;

/** Compile only. The class of the platform answers at run time. */
public class JsResult {
    public interface ResultReceiver {
        void onJsResultComplete(JsResult result);
    }

    public JsResult(ResultReceiver receiver) {}

    public final void cancel() {}

    public final void confirm() {}

    public final boolean getResult() {
        return false;
    }
}

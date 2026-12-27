package android.webkit;

/** Compile only. The class of the platform answers at run time. */
public class JsPromptResult extends JsResult {
    public JsPromptResult(ResultReceiver receiver) {
        super(receiver);
    }

    public void confirm(String result) {}

    public String getStringResult() {
        return null;
    }
}

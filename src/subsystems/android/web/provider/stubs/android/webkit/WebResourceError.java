package android.webkit;

/** Compile only. The class of the platform answers at run time. */
public abstract class WebResourceError {
    public WebResourceError() {}

    public abstract int getErrorCode();

    public abstract CharSequence getDescription();
}

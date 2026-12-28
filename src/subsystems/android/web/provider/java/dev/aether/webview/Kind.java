package dev.aether.webview;

/** The messages of a page, as `src/subsystems/android/web/mod.rs` lists them. */
final class Kind {
    // From the app.
    static final int OPEN = 1;
    static final int CLOSE = 2;
    static final int PLACE = 3;
    static final int LOAD = 4;
    static final int COMMAND = 5;
    static final int EVALUATE = 6;
    static final int SETTING = 7;
    static final int OBJECTS = 8;
    static final int MOVE = 9;
    static final int GET_COOKIE = 10;
    static final int SET_COOKIE = 11;
    static final int CLEAR_COOKIES = 12;
    static final int ANSWER = 13;
    static final int POINTER = 14;
    static final int SCROLL = 15;
    static final int FIND = 16;
    // From the page.
    static final int STARTED = 64;
    static final int COMMITTED = 65;
    static final int FINISHED = 66;
    static final int STATE = 67;
    static final int FAILED = 68;
    static final int REPLY = 69;
    static final int CALL = 70;
    static final int NAVIGATE = 71;
    static final int DIALOG = 72;
    static final int HTTP_ERROR = 73;
    static final int DOWNLOAD = 74;
    static final int GONE = 75;
    static final int SCROLLED = 76;
    static final int FETCH = 77;

    private Kind() {}
}

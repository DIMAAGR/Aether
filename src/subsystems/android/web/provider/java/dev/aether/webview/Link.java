package dev.aether.webview;

import android.os.Binder;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.Parcel;
import android.os.RemoteException;
import android.util.Log;
import java.util.HashMap;
import java.util.Map;
import java.util.function.Consumer;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * The way to the pages of this process. Messages are one-way in both
 * directions, in order, and a long one travels in pieces.
 */
final class Link extends Binder {
    static final String DESCRIPTOR = "dev.aether.webview.IPages";
    static final int ATTACH = 0x575601;
    static final int SEND = 0x575602;
    static final int RECEIVE = 1;
    /** Characters in a piece. */
    private static final int PIECE = 60_000;
    /** Characters in a message. */
    private static final int LIMIT = 16_000_000;

    private static Link instance;

    private final IBinder pages;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final Map<Integer, Page> open = new HashMap<>();
    // Request numbers are process-wide. Page zero belongs to cookie calls,
    // which must survive destruction of any individual WebView.
    private static final class Pending {
        final int page;
        final Consumer<JSONObject> answer;

        Pending(int page, Consumer<JSONObject> answer) {
            this.page = page;
            this.answer = answer;
        }
    }

    private final Map<Integer, Pending> waiting = new HashMap<>();
    private final StringBuilder partial = new StringBuilder();
    private int lastPage;
    private int lastRequest;
    private boolean gone;

    private Link(IBinder pages) {
        this.pages = pages;
    }

    static synchronized Link get() {
        if (instance == null) {
            IBinder found;
            try {
                found = (IBinder) Class.forName("android.os.ServiceManager")
                        .getMethod("getService", String.class).invoke(null, "webviewupdate");
            } catch (ReflectiveOperationException e) {
                throw new IllegalStateException("no service manager", e);
            }
            if (found == null) throw new IllegalStateException("this session shows no web pages");
            Link link = new Link(found);
            link.attach();
            instance = link;
        }
        return instance;
    }

    private void attach() {
        Parcel request = Parcel.obtain();
        Parcel reply = Parcel.obtain();
        try {
            request.writeInterfaceToken(DESCRIPTOR);
            request.writeStrongBinder(this);
            pages.transact(ATTACH, request, reply, 0);
            reply.readException();
        } catch (RemoteException e) {
            throw new IllegalStateException("this session shows no web pages", e);
        } finally {
            request.recycle();
            reply.recycle();
        }
    }

    synchronized int add(Page page) {
        open.put(++lastPage, page);
        return lastPage;
    }

    synchronized void remove(int page) {
        open.remove(page);
        waiting.values().removeIf(call -> call.page == page);
    }

    private synchronized Consumer<JSONObject> takeReply(int page, int request) {
        Pending call = waiting.get(request);
        if (call == null || call.page != page) return null;
        waiting.remove(request);
        return call.answer;
    }

    /** Sends a question. Its answer comes in a thread of the Binder. */
    void ask(int kind, int page, JSONObject body, Consumer<JSONObject> answer) {
        int request = 0;
        synchronized (this) {
            if (!gone && (page == 0 || open.containsKey(page))) {
                do {
                    request = ++lastRequest;
                } while (request == 0 || waiting.containsKey(request));
                waiting.put(request, new Pending(page, answer));
            }
        }
        if (request == 0) {
            answer.accept(null);
            return;
        }
        boolean sent = false;
        try {
            sent = send(kind, page, request, body);
        } finally {
            if (!sent) {
                Consumer<JSONObject> left = takeReply(page, request);
                if (left != null) left.accept(null);
            }
        }
    }

    synchronized boolean send(int kind, int page, int request, JSONObject body) {
        if (gone) return false;
        String text = body.toString();
        if (text.length() > LIMIT) throw new IllegalArgumentException("too much for a page");
        int at = 0;
        do {
            int end = Math.min(text.length(), at + PIECE);
            // The session reads each piece as text, so a pair stays together.
            if (end < text.length() && Character.isHighSurrogate(text.charAt(end - 1))) end--;
            Parcel parcel = Parcel.obtain();
            try {
                parcel.writeInterfaceToken(DESCRIPTOR);
                parcel.writeInt(kind);
                parcel.writeInt(page);
                parcel.writeInt(request);
                parcel.writeInt(end < text.length() ? 1 : 0);
                parcel.writeString(text.substring(at, end));
                pages.transact(SEND, parcel, null, IBinder.FLAG_ONEWAY);
            } catch (RemoteException e) {
                Log.w(Factory.TAG, "the pages are gone", e);
                return false;
            } finally {
                parcel.recycle();
            }
            at = end;
        } while (at < text.length());
        return true;
    }

    static JSONObject body(Object... pairs) {
        JSONObject body = new JSONObject();
        try {
            for (int i = 0; i < pairs.length; i += 2) body.put((String) pairs[i], pairs[i + 1]);
        } catch (JSONException e) {
            throw new IllegalArgumentException(e);
        }
        return body;
    }

    @Override
    protected boolean onTransact(int code, Parcel data, Parcel reply, int flags) throws RemoteException {
        if (code != RECEIVE) return super.onTransact(code, data, reply, flags);
        data.enforceInterface(DESCRIPTOR);
        // Only the session itself, never another app that got hold of this.
        if (Binder.getCallingUid() != android.os.Process.SYSTEM_UID) return false;
        int kind = data.readInt();
        int number = data.readInt();
        int request = data.readInt();
        boolean more = data.readInt() != 0;
        String piece = data.readString();
        Page page;
        JSONObject body;
        Consumer<JSONObject> answer = null;
        synchronized (this) {
            partial.append(piece);
            if (partial.length() > LIMIT) throw new IllegalStateException("too much from a page");
            if (more) return true;
            String text = partial.toString();
            partial.setLength(0);
            try {
                body = new JSONObject(text);
            } catch (JSONException e) {
                Log.e(Factory.TAG, "a message that cannot be read, of kind " + kind, e);
                return true;
            }
            page = open.get(number);
            if (kind == Kind.REPLY) answer = takeReply(number, request);
        }
        if (kind == Kind.GONE) end();
        else if (kind == Kind.REPLY) {
            if (answer != null) answer.accept(body);
        } else if (page != null) {
            if (kind == Kind.CALL) page.called(request, body);
            else if (kind == Kind.FETCH) page.fetch.asked(request, body);
            else main.post(() -> page.receive(kind, request, body));
        }
        return true;
    }

    /** Nobody answers any more, so nobody waits. */
    private void end() {
        Pending[] left;
        Page[] detached;
        synchronized (this) {
            if (gone) return;
            gone = true;
            left = waiting.values().toArray(new Pending[0]);
            waiting.clear();
            detached = open.values().toArray(new Page[0]);
            open.clear();
        }
        // Both stream shutdown and application callbacks may reenter Binder.
        for (Page page : detached) page.fetch.end();
        for (Pending call : left) call.answer.accept(null);
    }
}

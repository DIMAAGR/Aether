package dev.aether.webview;

import android.graphics.Bitmap;
import android.webkit.WebBackForwardList;
import android.webkit.WebHistoryItem;
import java.util.ArrayList;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONObject;

/** A received history is immutable. Each public copy retains its own list,
 * so later navigation cannot rewrite an earlier observation. */
final class PageHistory extends WebBackForwardList {
    static PageHistory read(JSONObject body) {
        JSONArray list = body.optJSONArray("history");
        List<Item> items = new ArrayList<>();
        for (int i = 0; list != null && i < list.length(); i++) {
            JSONObject one = list.optJSONObject(i);
            if (one != null) items.add(new Item(one.optString("url"), one.optString("title")));
        }
        return new PageHistory(items, body.optInt("index", -1));
    }

    static PageHistory empty() {
        return new PageHistory(new ArrayList<>(), -1);
    }

    private static final class Item extends WebHistoryItem {
        private final String url;
        private final String title;

        Item(String url, String title) {
            this.url = url;
            this.title = title;
        }

        @Override
        public String getUrl() {
            return url;
        }

        @Override
        public String getOriginalUrl() {
            return url;
        }

        @Override
        public String getTitle() {
            return title;
        }

        @Override
        public Bitmap getFavicon() {
            return null;
        }

        @Override
        protected WebHistoryItem clone() {
            return new Item(url, title);
        }
    }

    private final transient List<Item> items;
    final int index;

    private PageHistory(List<Item> items, int index) {
        this.items = items;
        this.index = index;
    }

    @Override
    public WebHistoryItem getCurrentItem() {
        return getItemAtIndex(index);
    }

    @Override
    public int getCurrentIndex() {
        return index;
    }

    @Override
    public WebHistoryItem getItemAtIndex(int at) {
        return at < 0 || at >= items.size() ? null : items.get(at);
    }

    @Override
    public int getSize() {
        return items.size();
    }

    @Override
    protected WebBackForwardList clone() {
        return new PageHistory(new ArrayList<>(items), index);
    }
}

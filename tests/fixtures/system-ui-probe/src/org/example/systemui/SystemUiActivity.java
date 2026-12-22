package org.example.systemui;

import android.Manifest;
import android.app.Activity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.os.Bundle;
import android.os.Process;
import android.view.MotionEvent;
import android.view.View;
import android.widget.Toast;

/**
 * Shows where its own picture ends and asks for the two messages a user sees outside the app's views.
 *
 * <p>Four colored marks touch the corners, a one pixel ruler crosses the picture and the text says the size and
 * density Android gave. The three bands below are the controls: toast, notification, cancel. The text above them is
 * four more, from left to right: kill the own process, exit, throw, abort.
 */
public final class SystemUiActivity extends Activity {
    private static final int MARK = 60;
    private static final int[] CORNERS = {Color.RED, Color.GREEN, Color.BLUE, Color.MAGENTA};
    private static final String[] BANDS = {"TOAST", "NOTIFY", "CANCEL"};

    private String event = "NONE";
    private int posted;
    private View picture;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        getWindow().setDecorFitsSystemWindows(false);
        NotificationManager manager = getSystemService(NotificationManager.class);
        manager.createNotificationChannel(
                new NotificationChannel("probe", "Probe", NotificationManager.IMPORTANCE_HIGH));
        picture = new Picture();
        setContentView(picture);
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        say(intent.getStringExtra("from"));
    }

    private void leave(int way) {
        if (way == 0) {
            Process.killProcess(Process.myPid());
        } else if (way == 1) {
            System.exit(0);
        } else if (way == 2) {
            throw new IllegalStateException("asked by the fixture");
        } else {
            Process.sendSignal(Process.myPid(), 6);
        }
    }

    private void say(String what) {
        event = what;
        picture.invalidate();
    }

    private void press(int band) {
        NotificationManager manager = getSystemService(NotificationManager.class);
        if (band == 0) {
            Toast.makeText(this, "TOASTED", Toast.LENGTH_LONG).show();
            say("TOAST");
        } else if (band == 2) {
            manager.cancel(posted);
            say("CANCELLED");
        } else if (checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 1);
        } else {
            manager.notify(++posted, new Notification.Builder(this, "probe")
                    .setSmallIcon(android.R.drawable.ic_dialog_info)
                    .setContentTitle("Probe " + posted)
                    .setContentText("Posted by the fixture")
                    .setContentIntent(open("BODY", 1))
                    .setDeleteIntent(open("SWIPED", 2))
                    .addAction(new Notification.Action.Builder(null, "Answer", open("ACTION", 3)).build())
                    .setAutoCancel(true)
                    .build());
            say(manager.areNotificationsEnabled() ? "POSTED" : "BLOCKED");
        }
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] names, int[] results) {
        say(results.length == 1 && results[0] == PackageManager.PERMISSION_GRANTED ? "ALLOWED" : "DENIED");
    }

    private PendingIntent open(String from, int request) {
        Intent intent = new Intent(this, SystemUiActivity.class)
                .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP).putExtra("from", from);
        return PendingIntent.getActivity(this, request, intent,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    private final class Picture extends View {
        private final Paint paint = new Paint();

        Picture() {
            super(SystemUiActivity.this);
        }

        private float band(int index) {
            return getHeight() * (0.4f + 0.2f * index);
        }

        @Override
        protected void onDraw(Canvas canvas) {
            int w = getWidth(), h = getHeight();
            canvas.drawColor(Color.WHITE);
            paint.setAntiAlias(false);
            for (int i = 0; i < 4; i++) {
                float x = i % 2 == 0 ? 0 : w - MARK, y = i < 2 ? 0 : h - MARK;
                paint.setColor(CORNERS[i]);
                canvas.drawRect(x, y, x + MARK, y + MARK, paint);
            }
            paint.setColor(Color.BLACK);
            for (int x = w / 4; x < w * 3 / 4; x += 2) {
                canvas.drawRect(x, 4, x + 1, 24, paint);
            }
            paint.setAntiAlias(true);
            float size = Math.min(w / 14f, h / 12f);
            paint.setTextSize(size);
            canvas.drawText(w + "x" + h, MARK * 2, h * 0.15f, paint);
            canvas.drawText("DPI" + getResources().getDisplayMetrics().densityDpi, MARK * 2, h * 0.23f, paint);
            canvas.drawText(event, MARK * 2, h * 0.31f, paint);
            for (int i = 0; i < 3; i++) {
                paint.setColor(i == 1 ? 0xffd0d0ff : 0xffe8e8e8);
                canvas.drawRect(MARK * 1.5f, band(i), w - MARK * 1.5f, band(i) + h * 0.15f, paint);
                paint.setColor(Color.BLACK);
                canvas.drawText(BANDS[i], MARK * 2, band(i) + h * 0.1f, paint);
            }
        }

        @Override
        public boolean onTouchEvent(MotionEvent touch) {
            if (touch.getActionMasked() == MotionEvent.ACTION_UP) {
                if (touch.getY() < getHeight() * 0.35f) {
                    leave((int) (touch.getX() * 4 / getWidth()));
                }
                for (int i = 0; i < 3; i++) {
                    if (touch.getY() >= band(i) && touch.getY() < band(i) + getHeight() * 0.15f) {
                        press(i);
                    }
                }
            }
            return true;
        }
    }
}

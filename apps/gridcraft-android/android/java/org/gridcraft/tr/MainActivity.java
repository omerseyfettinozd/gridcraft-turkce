package org.gridcraft.tr;

import android.app.NativeActivity;
import android.content.Context;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.text.InputType;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;

/**
 * NativeActivity plus a real text connection to the soft keyboard.
 *
 * <p>NativeActivity's own content view offers the keyboard no InputConnection. Keyboards then
 * send letters as key events, but Backspace goes to the (missing) connection and is lost, and
 * letters with no key code, such as Turkish ğ, ş and ı, cannot be sent at all. This activity puts
 * a 1×1 focused view next to the native one whose connection hands every committed character and
 * every editing key straight to the Rust side (see {@code src/ime.rs}). The Rust side decides when
 * the keyboard is wanted; this class polls that and shows or hides it.
 */
public class MainActivity extends NativeActivity {
    // Must match `ime.rs`.
    static final int KEY_BACKSPACE = 1, KEY_DELETE = 2, KEY_ENTER = 3, KEY_TAB = 4, KEY_LEFT = 5,
            KEY_RIGHT = 6, KEY_UP = 7, KEY_DOWN = 8, KEY_ESCAPE = 9;

    static native void nativeText(int codePoint);
    static native void nativeKey(int key);
    /** 0 when no text field wants the keyboard, otherwise a number that changes on each new request. */
    static native int nativeImeWanted();

    private TextSink sink;
    private InputMethodManager imm;
    private int lastRequest;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Runnable poll = new Runnable() {
        @Override
        public void run() {
            syncKeyboard();
            handler.postDelayed(this, 80);
        }
    };

    static {
        // NativeActivity loads the library from native code, where the JVM cannot see its
        // `Java_…` functions; loading it here as well (the same file, so the same copy) binds them.
        System.loadLibrary("gridcraft");
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
        sink = new TextSink(this);
        addContentView(sink, new ViewGroup.LayoutParams(1, 1));
        sink.requestFocus();
    }

    @Override
    protected void onResume() {
        super.onResume();
        handler.removeCallbacks(poll);
        handler.post(poll);
    }

    @Override
    protected void onPause() {
        handler.removeCallbacks(poll);
        super.onPause();
    }

    /** Whether the keyboard is on screen, where the platform can say (Android 11+). */
    private Boolean keyboardVisible() {
        if (android.os.Build.VERSION.SDK_INT < 30) {
            return null;
        }
        android.view.WindowInsets insets = getWindow().getDecorView().getRootWindowInsets();
        return insets == null ? null : insets.isVisible(android.view.WindowInsets.Type.ime());
    }

    /**
     * A request counts as handled only once the keyboard is really up: a show sent before the
     * window has focus is ignored by the system, so it is sent again on the next poll.
     */
    private void syncKeyboard() {
        int request;
        try {
            request = nativeImeWanted();
        } catch (UnsatisfiedLinkError e) {
            return; // the native library is not loaded yet
        }
        if (request == lastRequest) {
            return;
        }
        Boolean visible = keyboardVisible();
        if (request != 0) {
            if (!sink.hasFocus()) {
                sink.requestFocus();
            }
            boolean sent = imm.showSoftInput(sink, 0);
            if (visible == null ? sent : visible) {
                lastRequest = request;
            }
        } else {
            if (visible == null || visible) {
                imm.hideSoftInputFromWindow(sink.getWindowToken(), 0);
            }
            lastRequest = 0;
        }
    }

    static final class TextSink extends View {
        TextSink(Context context) {
            super(context);
            setFocusable(true);
            setFocusableInTouchMode(true);
        }

        @Override
        public boolean onCheckIsTextEditor() {
            return true;
        }

        @Override
        public InputConnection onCreateInputConnection(EditorInfo out) {
            out.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
            out.imeOptions = EditorInfo.IME_FLAG_NO_FULLSCREEN | EditorInfo.IME_FLAG_NO_EXTRACT_UI
                    | EditorInfo.IME_ACTION_DONE;
            out.initialSelStart = 0;
            out.initialSelEnd = 0;
            return new Connection(this);
        }
    }

    /**
     * Mirrors what the keyboard does to its idea of the text as characters and keys. Composing
     * text (a word being typed with suggestions on) is shown live: it is typed, and when it
     * changes, it is erased with Backspace and typed again.
     */
    static final class Connection extends BaseInputConnection {
        private String composing = "";

        Connection(View view) {
            super(view, false);
        }

        private static void type(CharSequence text) {
            String s = text.toString();
            for (int i = 0; i < s.length(); ) {
                int cp = s.codePointAt(i);
                if (cp == '\n') {
                    nativeKey(KEY_ENTER);
                } else {
                    nativeText(cp);
                }
                i += Character.charCount(cp);
            }
        }

        private static void erase(int codePoints) {
            for (int i = 0; i < codePoints; i++) {
                nativeKey(KEY_BACKSPACE);
            }
        }

        private void dropComposing() {
            erase(composing.codePointCount(0, composing.length()));
            composing = "";
        }

        @Override
        public boolean setComposingText(CharSequence text, int newCursorPosition) {
            String next = text.toString();
            // Only retype what changed: the common case is one letter appended.
            int keep = 0;
            int max = Math.min(next.length(), composing.length());
            while (keep < max && next.charAt(keep) == composing.charAt(keep)) {
                keep++;
            }
            if (keep > 0 && Character.isHighSurrogate(next.charAt(keep - 1))) {
                keep--;
            }
            erase(composing.codePointCount(keep, composing.length()));
            type(next.substring(keep));
            composing = next;
            return true;
        }

        @Override
        public boolean commitText(CharSequence text, int newCursorPosition) {
            dropComposing();
            type(text);
            return true;
        }

        @Override
        public boolean finishComposingText() {
            composing = "";
            return true;
        }

        @Override
        public boolean deleteSurroundingText(int beforeLength, int afterLength) {
            if (!composing.isEmpty()) {
                // Keyboards delete inside the word they are composing this way too.
                int n = Math.min(beforeLength, composing.length());
                composing = composing.substring(0, composing.length() - n);
                beforeLength -= n;
                erase(n);
            }
            erase(beforeLength);
            for (int i = 0; i < afterLength; i++) {
                nativeKey(KEY_DELETE);
            }
            return true;
        }

        @Override
        public boolean deleteSurroundingTextInCodePoints(int beforeLength, int afterLength) {
            return deleteSurroundingText(beforeLength, afterLength);
        }

        @Override
        public boolean performEditorAction(int actionCode) {
            composing = "";
            nativeKey(KEY_ENTER);
            return true;
        }

        @Override
        public boolean sendKeyEvent(KeyEvent event) {
            if (event.getAction() == KeyEvent.ACTION_MULTIPLE && event.getCharacters() != null) {
                type(event.getCharacters());
                return true;
            }
            if (event.getAction() != KeyEvent.ACTION_DOWN) {
                return true;
            }
            switch (event.getKeyCode()) {
                case KeyEvent.KEYCODE_DEL:
                    if (!composing.isEmpty()) {
                        composing = composing.substring(0, composing.length() - 1);
                    }
                    nativeKey(KEY_BACKSPACE);
                    return true;
                case KeyEvent.KEYCODE_FORWARD_DEL: nativeKey(KEY_DELETE); return true;
                case KeyEvent.KEYCODE_ENTER:
                case KeyEvent.KEYCODE_NUMPAD_ENTER: composing = ""; nativeKey(KEY_ENTER); return true;
                case KeyEvent.KEYCODE_TAB: nativeKey(KEY_TAB); return true;
                case KeyEvent.KEYCODE_DPAD_LEFT: nativeKey(KEY_LEFT); return true;
                case KeyEvent.KEYCODE_DPAD_RIGHT: nativeKey(KEY_RIGHT); return true;
                case KeyEvent.KEYCODE_DPAD_UP: nativeKey(KEY_UP); return true;
                case KeyEvent.KEYCODE_DPAD_DOWN: nativeKey(KEY_DOWN); return true;
                case KeyEvent.KEYCODE_ESCAPE: nativeKey(KEY_ESCAPE); return true;
                default:
                    int cp = event.getUnicodeChar(event.getMetaState());
                    if (cp > 0) {
                        nativeText(cp);
                    }
                    return true;
            }
        }
    }
}

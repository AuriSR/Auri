// Asking a toolkit on its own thread, and never for long: a program that is
// busy is told to Auri as busy, at once for every question after the first
// that found it so, until it has come back.
package auri.java;

import java.awt.EventQueue;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

public final class Edt {
    /** How long a question waits for the program's thread. */
    public static final long WAIT_MS = 1500;

    /** A thing done on a toolkit's thread some time later. */
    public interface Poster {
        void post(Runnable work);
    }

    public static final Poster SWING = new Poster() {
        @Override
        public void post(Runnable work) {
            EventQueue.invokeLater(work);
        }
    };

    private final Poster poster;
    /** What was sent to a thread that did not answer in time: until it runs, the thread is busy. */
    private volatile FutureTask<Object> probe;

    public Edt(Poster poster) {
        this.poster = poster;
    }

    public <T> T call(Callable<T> work) throws Exception {
        FutureTask<Object> pending = probe;
        if (pending != null) {
            if (!pending.isDone()) {
                throw new Link.Busy();
            }
            probe = null;
        }
        FutureTask<T> task = new FutureTask<T>(work);
        poster.post(task);
        try {
            return task.get(WAIT_MS, TimeUnit.MILLISECONDS);
        } catch (InterruptedException ended) {
            // Not waited for: not done either, when it has not begun.
            task.cancel(false);
            throw ended;
        } catch (TimeoutException late) {
            // Not begun: never done. Begun: left to finish, its answer unread.
            task.cancel(false);
            FutureTask<Object> sent = new FutureTask<Object>(new Callable<Object>() {
                @Override
                public Object call() {
                    return null;
                }
            });
            probe = sent;
            poster.post(sent);
            throw new Link.Busy();
        } catch (ExecutionException failed) {
            Throwable cause = failed.getCause();
            if (cause instanceof Exception) {
                throw (Exception) cause;
            }
            throw failed;
        }
    }
}

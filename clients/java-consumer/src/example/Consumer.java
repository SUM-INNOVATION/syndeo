package example;

import com.sum.syndeo.runtime.EventStream;
import com.sum.syndeo.runtime.Model.ActorKind;
import com.sum.syndeo.runtime.Model.CreateSession;
import com.sum.syndeo.runtime.Model.DeletionReport;
import com.sum.syndeo.runtime.Model.FieldInfo;
import com.sum.syndeo.runtime.Model.FieldValue;
import com.sum.syndeo.runtime.Model.Frame;
import com.sum.syndeo.runtime.Model.ImageFormat;
import com.sum.syndeo.runtime.Model.IssueActorToken;
import com.sum.syndeo.runtime.Model.NetworkPolicy;
import com.sum.syndeo.runtime.Model.Phase;
import com.sum.syndeo.runtime.Model.ProfileKind;
import com.sum.syndeo.runtime.Model.SessionInfo;
import com.sum.syndeo.runtime.Model.StreamMessage;
import com.sum.syndeo.runtime.RuntimeClient;
import java.net.URI;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.SecureRandom;
import java.time.Duration;
import java.util.List;
import java.util.Optional;

/**
 * A program of a customer's, using the Java SDK from its jar, as delivered. It is compiled and run
 * with nothing but a JDK, the SDK's jar and the Jackson jars it needs: see ../README.md.
 *
 * <p>It reads where the runtime is, the CA that vouches for it, and an application's token from
 * SYNDEO_BASE, SYNDEO_CA (a PEM file) and SYNDEO_TOKEN. Each step it finishes, it says so on a
 * line of its own, starting "consumer: "; any failure ends it with an exception.
 */
public final class Consumer {
    private static final Duration WAIT = Duration.ofSeconds(15);

    private Consumer() {}

    public static void main(String[] args) throws Exception {
        say("Java " + Runtime.version() + " from " + System.getProperty("java.vendor"));
        URI base = URI.create(env("SYNDEO_BASE"));
        byte[] ca = Files.readAllBytes(Path.of(env("SYNDEO_CA")));
        RuntimeClient app = RuntimeClient.trusting(base, env("SYNDEO_TOKEN"), ca);

        say("engine " + app.capabilities().engine().name());

        // A consequential call with a key of our own: sent twice, it does its work once.
        String run = suffix();
        String key = RuntimeClient.newIdempotencyKey();
        CreateSession body = CreateSession.of(ProfileKind.EPHEMERAL)
                .withNetwork(NetworkPolicy.allowing("https://forms.example"))
                .withLabel("consumer " + run);
        SessionInfo session = app.createSession(body, key);
        SessionInfo again = app.createSession(body, key);
        check(again.id().equals(session.id()), "the same key gives back the same session");
        say("one session for one key, sent twice");

        String s = session.id();
        DeletionReport deleted;
        try {
            String agentId = "act_consumer" + run;
            List<String> scopes = List.of(
                    "sessions:read", "browser:navigate", "browser:observe", "browser:interact", "media:view", "control");
            RuntimeClient agent = app.as(app.issueActorToken(
                            new IssueActorToken(ActorKind.AGENT, agentId, scopes, List.of(s), 600))
                    .token());
            long epoch = app.assign(s, agentId).control().epoch();
            agent.navigate(s, epoch, "https://forms.example/form");
            FieldInfo name = agent.fields(s).labelled("Full name").orElseThrow();
            agent.typeText(s, epoch, name.element(), "Ada Lovelace", true, null);
            check(agent.verifyField(s, name.element(), new FieldValue.Text("Ada Lovelace")).matches(),
                    "the field holds what was typed");
            say("typed into the mock's form, and verified it");

            try (EventStream events = agent.events(agent.startStream(s, 2))) {
                Frame frame = null;
                long deadline = System.nanoTime() + WAIT.toNanos();
                while (frame == null && System.nanoTime() < deadline) {
                    Optional<StreamMessage> m = events.next(Duration.ofSeconds(1));
                    if (m.isPresent() && m.get() instanceof StreamMessage.FrameMessage f) {
                        frame = f.frame();
                    }
                }
                if (frame == null) {
                    throw new IllegalStateException("no frame within " + WAIT.toSeconds() + " s");
                }
                check(ImageFormat.PNG.equals(frame.format()), "the frame is a PNG");
                say("a PNG frame, " + frame.width() + "x" + frame.height());

                Phase phase = app.completeSession(s).control().phase();
                check(Phase.COMPLETED.equals(phase), "the session completed");
                boolean ended = false;
                deadline = System.nanoTime() + WAIT.toNanos();
                while (!ended && System.nanoTime() < deadline) {
                    Optional<StreamMessage> m = events.next(Duration.ofSeconds(1));
                    if (m.isPresent() && m.get() instanceof StreamMessage.Ended) {
                        ended = true;
                    } else if (m.isEmpty() && events.isFinished()) {
                        break;
                    }
                }
                check(ended, "the stream says it ended");
                say("completed, and the stream said it ended");
            }
        } finally {
            deleted = app.deleteSession(s);
        }
        check(deleted.profileRemoved(), "the session's profile was removed");
        say("deleted, profile removed");
        say("done");
    }

    private static String env(String name) {
        String v = System.getenv(name);
        if (v == null || v.isEmpty()) {
            throw new IllegalStateException(name + " is not set");
        }
        return v;
    }

    private static String suffix() {
        String digits = "abcdefghijklmnopqrstuvwxyz234567";
        SecureRandom r = new SecureRandom();
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < 8; i++) {
            b.append(digits.charAt(r.nextInt(digits.length())));
        }
        return b.toString();
    }

    private static void check(boolean holds, String what) {
        if (!holds) {
            throw new IllegalStateException("not so: " + what);
        }
    }

    private static void say(String line) {
        System.out.println("consumer: " + line);
        System.out.flush();
    }
}

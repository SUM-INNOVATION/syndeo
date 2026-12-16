import java.io.IOException;
import java.io.InputStream;
import java.io.Reader;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.time.Duration;
import java.time.OffsetDateTime;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.Enumeration;
import java.util.HexFormat;
import java.util.List;
import java.util.Properties;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;
import java.util.jar.Manifest;
import java.util.regex.Pattern;
import java.util.spi.ToolProvider;
import java.util.stream.Stream;

/**
 * Builds the Syndeo runtime client for Java (the SDK) with the JDK alone: its javac, jar and
 * javadoc. No Python, Maven, Gradle or Kotlin. Run it from {@code clients/java} with the JDK's
 * source launcher:
 *
 * <pre>
 *   java BuildSdk.java deps DEPS          fetch the SDK's dependencies (deps.lock, role sdk) into
 *                                         DEPS, each checked against its SHA-256
 *   java BuildSdk.java jars DEPS OUT      compile, then the jar and the sources jar, into OUT
 *   java BuildSdk.java javadoc DEPS OUT   the javadoc jar, into OUT
 * </pre>
 *
 * <p>Every jar entry is stamped with {@code date} from sdk.properties, and entries are added in
 * sorted order, so the same source, version, date and JDK build give the same bytes. That needs
 * {@code jar --date}, which came in JDK 19; CI builds with Azul Zulu 21. The classes are compiled
 * with {@code --release 17} and run on Java 17 or later.
 *
 * <p>OUT gets the jars, LICENSE, DEPENDENCIES.md and SHA256SUMS, which lists every other file
 * there.
 */
public final class BuildSdk {
    private static final String ARTIFACT = "syndeo-runtime-client";
    private static final String PACKAGE_DIR = "com/sum/syndeo/runtime/";
    private static final Path SOURCES = Path.of("src", "main", "java");
    private static final Pattern VERSION = Pattern.compile("[0-9]+\\.[0-9]+\\.[0-9]+(-[0-9A-Za-z.]+)?");

    private BuildSdk() {}

    record Dep(String name, String sha256, String url) {}

    record Props(String version, String date) {}

    public static void main(String[] args) throws Exception {
        if (!Files.isRegularFile(Path.of("deps.lock")) || !Files.isDirectory(SOURCES)) {
            die("run this from clients/java");
        }
        if (args.length == 2 && args[0].equals("deps")) {
            deps(Path.of(args[1]));
        } else if (args.length == 3 && args[0].equals("jars")) {
            jars(Path.of(args[1]), Path.of(args[2]));
        } else if (args.length == 3 && args[0].equals("javadoc")) {
            javadoc(Path.of(args[1]), Path.of(args[2]));
        } else {
            System.err.println("usage: java BuildSdk.java deps DEPS | jars DEPS OUT | javadoc DEPS OUT");
            System.exit(2);
        }
    }

    // ------------------------------------------------------------------ dependencies

    /** deps.lock's rows for the SDK: what it needs at run time. */
    static List<Dep> sdkDeps() throws IOException {
        List<Dep> out = new ArrayList<>();
        for (String line : Files.readAllLines(Path.of("deps.lock"), StandardCharsets.UTF_8)) {
            String t = line.strip();
            if (t.isEmpty() || t.startsWith("#")) {
                continue;
            }
            String[] f = t.split("\\s+");
            if (f.length != 4) {
                die("deps.lock: not role, file, sha256 and url: " + t);
            }
            if (!f[3].startsWith("https://")) {
                die("deps.lock: " + f[1] + " is not fetched over https");
            }
            if (f[0].equals("sdk")) {
                out.add(new Dep(f[1], f[2], f[3]));
            }
        }
        if (out.isEmpty()) {
            die("deps.lock pins nothing for the SDK");
        }
        return out;
    }

    static void deps(Path dir) throws IOException, InterruptedException {
        Files.createDirectories(dir);
        HttpClient http = HttpClient.newBuilder()
                .followRedirects(HttpClient.Redirect.NEVER)
                .connectTimeout(Duration.ofSeconds(30))
                .build();
        for (Dep d : sdkDeps()) {
            Path target = dir.resolve(d.name());
            if (Files.isRegularFile(target) && sha256(target).equals(d.sha256())) {
                say(d.name() + ": already there, and checked");
                continue;
            }
            Path part = dir.resolve(d.name() + ".part");
            Files.deleteIfExists(part);
            HttpRequest request = HttpRequest.newBuilder(URI.create(d.url()))
                    .timeout(Duration.ofMinutes(2))
                    .GET()
                    .build();
            HttpResponse<Path> r = http.send(request, HttpResponse.BodyHandlers.ofFile(part));
            if (r.statusCode() != 200) {
                Files.deleteIfExists(part);
                die(d.url() + ": status " + r.statusCode());
            }
            String got = sha256(part);
            if (!got.equals(d.sha256())) {
                Files.delete(part);
                die(d.name() + " has SHA-256 " + got + ", not " + d.sha256() + " as deps.lock pins");
            }
            Files.move(part, target, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
            say(d.name() + ": fetched and checked");
        }
    }

    /** The SDK's dependencies in {@code dir}, each checked; fetching is {@code deps}'s job. */
    static List<Path> classPath(Path dir) throws IOException {
        List<Path> out = new ArrayList<>();
        for (Dep d : sdkDeps()) {
            Path p = dir.resolve(d.name());
            if (!Files.isRegularFile(p)) {
                die(p + " is missing: run `java BuildSdk.java deps " + dir + "` first");
            }
            String got = sha256(p);
            if (!got.equals(d.sha256())) {
                die(p + " has SHA-256 " + got + ", not " + d.sha256() + " as deps.lock pins");
            }
            out.add(p);
        }
        return out;
    }

    // ------------------------------------------------------------------ the jars

    static void jars(Path deps, Path out) throws IOException {
        Props props = props();
        List<Path> cp = classPath(deps);
        checkDependenciesFile();
        Files.createDirectories(out);
        Path work = Files.createTempDirectory("syndeo-sdk-");
        try {
            Path classes = work.resolve("classes");
            List<String> sources = files(SOURCES, ".java");
            List<String> javac = new ArrayList<>(List.of(
                    "--release", "17",
                    "-encoding", "UTF-8",
                    "-proc:none",
                    "-Xlint:all,-serial",
                    "-Werror",
                    "-d", classes.toString(),
                    "-cp", joined(cp)));
            for (String s : sources) {
                javac.add(SOURCES.resolve(s).toString());
            }
            tool("javac", javac);

            Path meta = meta(work);
            Path manifest = manifest(work, props);

            Path jar = out.resolve(ARTIFACT + "-" + props.version() + ".jar");
            List<String> a = jarArgs(props, jar, manifest);
            for (String c : files(classes, ".class")) {
                a.addAll(List.of("-C", classes.toString(), c));
            }
            a.addAll(metaArgs(meta));
            tool("jar", a);

            Path sourcesJar = out.resolve(ARTIFACT + "-" + props.version() + "-sources.jar");
            List<String> s = jarArgs(props, sourcesJar, manifest);
            for (String f : sources) {
                s.addAll(List.of("-C", SOURCES.toString(), f));
            }
            s.addAll(metaArgs(meta));
            tool("jar", s);

            Files.copy(license(), out.resolve("LICENSE"), StandardCopyOption.REPLACE_EXISTING);
            Files.copy(Path.of("DEPENDENCIES.md"), out.resolve("DEPENDENCIES.md"), StandardCopyOption.REPLACE_EXISTING);

            int n = inspect(jar, props, true);
            say(jar.getFileName() + ": " + n + " classes, all in " + PACKAGE_DIR + ", none of them starting programs");
            inspect(sourcesJar, props, false);
            sums(out);
        } finally {
            delete(work);
        }
    }

    static void javadoc(Path deps, Path out) throws IOException {
        Props props = props();
        List<Path> cp = classPath(deps);
        Files.createDirectories(out);
        Path work = Files.createTempDirectory("syndeo-sdk-doc-");
        try {
            Path api = work.resolve("api");
            String title = "Syndeo runtime client for Java " + props.version();
            tool("javadoc", List.of(
                    "--release", "17",
                    "-encoding", "UTF-8",
                    "-docencoding", "UTF-8",
                    "-charset", "UTF-8",
                    "-notimestamp",
                    "-quiet",
                    "-d", api.toString(),
                    "-cp", joined(cp),
                    "-sourcepath", SOURCES.toString(),
                    "-subpackages", "com.sum.syndeo.runtime",
                    "-doctitle", title,
                    "-windowtitle", title));
            List<String> pages = files(api, "");
            int checked = noRemoteResources(api, pages);
            say("javadoc: " + pages.size() + " files; " + checked + " pages and stylesheets load nothing from elsewhere");
            for (String p : pages) {
                if (p.startsWith("legal/")) {
                    say("javadoc: third-party notice the JDK's javadoc added: " + p);
                }
            }

            Path meta = meta(work);
            Path manifest = manifest(work, props);
            Path jar = out.resolve(ARTIFACT + "-" + props.version() + "-javadoc.jar");
            List<String> a = jarArgs(props, jar, manifest);
            for (String p : pages) {
                a.addAll(List.of("-C", api.toString(), p));
            }
            a.addAll(metaArgs(meta));
            tool("jar", a);
            inspect(jar, props, false);
            sums(out);
        } finally {
            delete(work);
        }
    }

    static Props props() throws IOException {
        if (Runtime.version().feature() < 19) {
            die("building needs JDK 19 or later, for jar --date; this is " + Runtime.version()
                    + " (the SDK it builds runs on 17)");
        }
        Properties p = new Properties();
        try (Reader r = Files.newBufferedReader(Path.of("sdk.properties"), StandardCharsets.UTF_8)) {
            p.load(r);
        }
        String version = p.getProperty("version", "");
        String date = p.getProperty("date", "");
        if (!VERSION.matcher(version).matches()) {
            die("sdk.properties: version " + version + " is not MAJOR.MINOR.PATCH[-LABEL]");
        }
        OffsetDateTime.parse(date);
        return new Props(version, date);
    }

    /** DEPENDENCIES.md names each of the SDK's dependencies, with the SHA-256 deps.lock pins. */
    static void checkDependenciesFile() throws IOException {
        String text = Files.readString(Path.of("DEPENDENCIES.md"), StandardCharsets.UTF_8);
        for (Dep d : sdkDeps()) {
            if (!text.contains(d.name()) || !text.contains(d.sha256())) {
                die("DEPENDENCIES.md does not name " + d.name() + " with its SHA-256 " + d.sha256());
            }
        }
    }

    static Path license() {
        Path p = Path.of("..", "..", "LICENSE");
        if (!Files.isRegularFile(p)) {
            die("no LICENSE at the repository's root");
        }
        return p;
    }

    /** META-INF/LICENSE and META-INF/DEPENDENCIES.md, under {@code work/meta}. */
    static Path meta(Path work) throws IOException {
        Path meta = work.resolve("meta");
        Path inf = meta.resolve("META-INF");
        Files.createDirectories(inf);
        Files.copy(license(), inf.resolve("LICENSE"), StandardCopyOption.REPLACE_EXISTING);
        Files.copy(Path.of("DEPENDENCIES.md"), inf.resolve("DEPENDENCIES.md"), StandardCopyOption.REPLACE_EXISTING);
        return meta;
    }

    static List<String> metaArgs(Path meta) {
        return List.of(
                "-C", meta.toString(), "META-INF/LICENSE",
                "-C", meta.toString(), "META-INF/DEPENDENCIES.md");
    }

    static Path manifest(Path work, Props props) throws IOException {
        Path m = work.resolve("MANIFEST.MF");
        Files.writeString(m, String.join("\n",
                        "Manifest-Version: 1.0",
                        "Automatic-Module-Name: com.sum.syndeo.runtime",
                        "Implementation-Title: Syndeo runtime client for Java",
                        "Implementation-Version: " + props.version(),
                        "Implementation-Vendor: SUM-INNOVATION",
                        "")
                + "\n", StandardCharsets.UTF_8);
        return m;
    }

    static List<String> jarArgs(Props props, Path jar, Path manifest) throws IOException {
        Files.deleteIfExists(jar);
        return new ArrayList<>(List.of(
                "--create",
                "--date=" + props.date(),
                "--file=" + jar,
                "--manifest=" + manifest));
    }

    /**
     * What a built jar holds, checked: its manifest; only META-INF and, for the class jar, classes
     * of the SDK's one package that do not refer to java.lang.Process. Returns the classes counted.
     */
    static int inspect(Path jar, Props props, boolean classes) throws IOException {
        int n = 0;
        boolean license = false;
        boolean dependencies = false;
        try (JarFile j = new JarFile(jar.toFile())) {
            Manifest m = j.getManifest();
            if (m == null
                    || !"com.sum.syndeo.runtime".equals(m.getMainAttributes().getValue("Automatic-Module-Name"))
                    || !props.version().equals(m.getMainAttributes().getValue("Implementation-Version"))) {
                die(jar + ": its manifest does not name the module and version");
            }
            Enumeration<JarEntry> entries = j.entries();
            while (entries.hasMoreElements()) {
                JarEntry e = entries.nextElement();
                String name = e.getName();
                if (name.equals("META-INF/LICENSE")) {
                    license = true;
                }
                if (name.equals("META-INF/DEPENDENCIES.md")) {
                    dependencies = true;
                }
                if (name.startsWith("META-INF/") || !classes) {
                    continue;
                }
                boolean ours = name.startsWith(PACKAGE_DIR)
                        && name.endsWith(".class")
                        && name.indexOf('/', PACKAGE_DIR.length()) < 0;
                if (!ours) {
                    die(jar + ": " + name + " is not one of the SDK's classes");
                }
                try (InputStream in = j.getInputStream(e)) {
                    String text = new String(in.readAllBytes(), StandardCharsets.ISO_8859_1);
                    if (text.contains("java/lang/Process")) {
                        die(jar + ": " + name + " refers to java.lang.Process: the SDK starts no programs");
                    }
                }
                n++;
            }
        }
        if (!license || !dependencies) {
            die(jar + ": no META-INF/LICENSE or META-INF/DEPENDENCIES.md");
        }
        if (classes && n == 0) {
            die(jar + ": no classes");
        }
        return n;
    }

    /** Pages and stylesheets that would load a script, stylesheet, image or font from elsewhere. */
    static int noRemoteResources(Path api, List<String> files) throws IOException {
        Pattern[] remote = {
            Pattern.compile("(?i)<script[^>]*\\ssrc\\s*=\\s*[\"']?(https?:)?//"),
            Pattern.compile("(?i)<link[^>]*\\shref\\s*=\\s*[\"']?(https?:)?//"),
            Pattern.compile("(?i)<img[^>]*\\ssrc\\s*=\\s*[\"']?(https?:)?//"),
            Pattern.compile("(?i)url\\(\\s*[\"']?(https?:)?//"),
            Pattern.compile("(?i)@import\\s+(url\\()?\\s*[\"']?(https?:)?//"),
        };
        int checked = 0;
        for (String f : files) {
            if (!f.endsWith(".html") && !f.endsWith(".css")) {
                continue;
            }
            String text = Files.readString(api.resolve(f), StandardCharsets.UTF_8);
            for (Pattern p : remote) {
                if (p.matcher(text).find()) {
                    die("javadoc: " + f + " loads something from elsewhere (" + p.pattern() + ")");
                }
            }
            checked++;
        }
        return checked;
    }

    /** SHA256SUMS: every other file in {@code out}, as sha256sum writes them. */
    static void sums(Path out) throws IOException {
        StringBuilder s = new StringBuilder();
        for (String f : files(out, "")) {
            if (f.equals("SHA256SUMS") || f.contains("/")) {
                continue;
            }
            s.append(sha256(out.resolve(f))).append("  ").append(f).append('\n');
        }
        Files.writeString(out.resolve("SHA256SUMS"), s.toString(), StandardCharsets.UTF_8);
        say("SHA256SUMS:\n" + s.toString().strip());
    }

    // ------------------------------------------------------------------ helpers

    /** Regular files under {@code root} ending in {@code suffix}: relative, with '/', sorted. */
    static List<String> files(Path root, String suffix) throws IOException {
        List<String> out = new ArrayList<>();
        try (Stream<Path> walk = Files.walk(root)) {
            for (Path p : (Iterable<Path>) walk::iterator) {
                if (Files.isRegularFile(p) && p.getFileName().toString().endsWith(suffix)) {
                    out.add(root.relativize(p).toString().replace('\\', '/'));
                }
            }
        }
        out.sort(Comparator.naturalOrder());
        return out;
    }

    static String joined(List<Path> paths) {
        List<String> s = new ArrayList<>();
        for (Path p : paths) {
            s.add(p.toString());
        }
        return String.join(java.io.File.pathSeparator, s);
    }

    static void tool(String name, List<String> args) {
        ToolProvider t = ToolProvider.findFirst(name)
                .orElseThrow(() -> new IllegalStateException("this JDK has no " + name));
        int files = 0;
        for (String a : args) {
            if (a.endsWith(".java") || a.endsWith(".class") || a.endsWith(".html")) {
                files++;
            }
        }
        say("+ " + name + " " + String.join(" ", args.subList(0, Math.min(args.size(), 24)))
                + (args.size() > 24 ? " ... (" + args.size() + " arguments, " + files + " source, class or page files)" : ""));
        int code = t.run(System.out, System.err, args.toArray(new String[0]));
        if (code != 0) {
            die(name + " failed, with " + code);
        }
    }

    static String sha256(Path p) throws IOException {
        MessageDigest md;
        try {
            md = MessageDigest.getInstance("SHA-256");
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
        try (InputStream in = Files.newInputStream(p)) {
            byte[] buf = new byte[1 << 16];
            int n;
            while ((n = in.read(buf)) > 0) {
                md.update(buf, 0, n);
            }
        }
        return HexFormat.of().formatHex(md.digest());
    }

    static void delete(Path root) throws IOException {
        if (!Files.exists(root)) {
            return;
        }
        try (Stream<Path> walk = Files.walk(root)) {
            List<Path> all = new ArrayList<>();
            walk.forEach(all::add);
            all.sort(Comparator.reverseOrder());
            for (Path p : all) {
                Files.delete(p);
            }
        }
    }

    static void say(String s) {
        System.out.println("BuildSdk: " + s);
        System.out.flush();
    }

    static void die(String s) {
        System.err.println("BuildSdk: " + s);
        System.exit(1);
    }
}

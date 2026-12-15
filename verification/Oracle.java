import java.io.*;
import java.nio.file.*;
import java.util.*;
import java.util.regex.*;
import javax.xml.transform.stream.StreamSource;
import javax.xml.XMLConstants;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.transform.dom.DOMSource;
import javax.xml.transform.dom.DOMResult;
import org.w3c.dom.*;
import java.math.BigDecimal;
import javax.xml.validation.*;
import org.xml.sax.SAXException;
import org.xml.sax.SAXParseException;
import org.xml.sax.helpers.DefaultHandler;

class Oracle {
    // Use the effective declaration after validation. xs:integer derives
    // from xs:decimal too, but hierarchy lengths are not GAEB decimals.
    static boolean decimal(TypeInfo type) {
        String xs = XMLConstants.W3C_XML_SCHEMA_NS_URI;
        // With a zero mask Xerces also reports xs:integer for the anonymous
        // simpleContent extension of tgDecimal_13_2 (3.1 OrderItem/Qty).
        int methods = TypeInfo.DERIVATION_RESTRICTION | TypeInfo.DERIVATION_EXTENSION;
        return type.isDerivedFrom(xs, "decimal", methods) && !type.isDerivedFrom(xs, "integer", methods);
    }

    static void values(Document source, Document typed, Path file) throws IOException {
        NodeList raw = source.getElementsByTagName("*");
        NodeList elements = typed.getElementsByTagName("*");
        if (raw.getLength() != elements.getLength()) throw new IllegalStateException();
        try (BufferedWriter output = Files.newBufferedWriter(file)) {
            for (int i = 0; i < elements.getLength(); i++) {
                Element element = (Element)elements.item(i);
                if (!decimal(element.getSchemaTypeInfo())) continue;
                String data = raw.item(i).getTextContent();
                String value = new BigDecimal(data.trim()).toPlainString();
                String lexical = data.replace("\r","\\r").replace("\n","\\n").replace("\t","\\t");
                output.write(element.getLocalName() + "\t" + lexical + "\t" + value + "\n");
            }
        }
    }

    // The branch fixtures are compact single-line ASCII XML. Xerces reports
    // the column after a closing tag. GAEB diagnostics point to its start tag.
    static final Pattern MARKER = Pattern.compile("<[^/!?<>][^<>]*>!invalid!</[^>]+>");

    static int lexical(Validator validator, Path source, Path report) throws Exception {
        String xml = Files.readString(source);
        if (!xml.chars().allMatch(c -> c >= 32 && c < 127) || xml.contains("<!DOCTYPE")) {
            throw new IllegalArgumentException("Expected compact generated XML: " + source);
        }
        Map<Integer, Integer> columns = new TreeMap<>();
        Matcher matcher = MARKER.matcher(xml);
        while (matcher.find()) columns.put(matcher.end() + 1, matcher.start() + 1);
        Set<Integer> errors = new TreeSet<>();
        validator.setErrorHandler(new DefaultHandler() {
            @Override public void error(SAXParseException e) throws SAXException {
                if (e.getLineNumber() != 1) throw e;
                errors.add(e.getColumnNumber());
            }
        });
        validator.validate(new StreamSource(new StringReader(xml)));
        if (errors.isEmpty() || !errors.equals(columns.keySet())) {
            throw new IllegalStateException("Mutation locations differ from Xerces: " + source);
        }
        try (BufferedWriter output = Files.newBufferedWriter(report)) {
            for (int end : errors) output.write("1\t" + columns.get(end) + "\n");
        }
        return errors.size();
    }

    public static void main(String[] args) throws Exception {
        var verdict = new PrintStream(System.out, true, java.nio.charset.StandardCharsets.UTF_8);
        SchemaFactory factory = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
        factory.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        factory.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "file");
        factory.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "file");
        factory.setProperty("javax.xml.catalog.files", Path.of(args[0]).toUri().toString());
        factory.setProperty("javax.xml.catalog.resolve", "continue");
        factory.setErrorHandler(new DefaultHandler() {
            @Override public void warning(SAXParseException e) throws SAXException { throw e; }
            @Override public void error(SAXParseException e) throws SAXException { throw e; }
        });
        var documents = DocumentBuilderFactory.newNSInstance();
        documents.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        documents.setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "");
        documents.setAttribute(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
        var parser = documents.newDocumentBuilder();
        parser.setErrorHandler(new DefaultHandler() {
            @Override public void error(SAXParseException e) throws SAXException { throw e; }
            @Override public void fatalError(SAXParseException e) throws SAXException { throw e; }
        });
        Path manifest = Path.of(args[1]);
        Path output = manifest.resolveSibling(manifest.getFileName() + ".data");
        Path numbers = Files.createDirectories(output.resolve("decimals"));
        Path positions = Files.createDirectories(output.resolve("locations"));
        int index = 0;
        Schema schema = null;
        String previous = "";
        for (String line : Files.readAllLines(manifest)) {
            String[] row = line.split("\t");
            if (!previous.equals(row[0])) {
                schema = factory.newSchema(new File(row[0]));
                previous = row[0];
            }
            Validator validator = schema.newValidator();
            validator.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
            validator.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
            String filename = (index++) + ".tsv";
            if ("type-invalid".equals(row[5])) {
                int count = Integer.parseInt(row[4]);
                Set<Integer> lines = new HashSet<>();
                validator.setErrorHandler(new DefaultHandler() {
                    @Override public void error(SAXParseException e) { lines.add(e.getLineNumber()); }
                });
                validator.validate(new StreamSource(new File(row[1])));
                if (lines.size() != count || lines.stream().anyMatch(n -> n < 2 || n > count + 1)) {
                    throw new IllegalStateException("Expected a violation for every type: " + row[1]);
                }
                System.out.println("invalid");
                continue;
            }
            if ("lexical".equals(row[5])) {
                int count = lexical(validator, Path.of(row[1]), positions.resolve(filename));
                verdict.println("invalid\t" + count + " invalid values");
                continue;
            }
            Path data = numbers.resolve(filename);
            try {
                Document document = parser.parse(new File(row[1]));
                Document original = (Document)document.cloneNode(true);
                DOMResult result = new DOMResult(document);
                validator.validate(new DOMSource(document), result);
                values(original, document, data);
                verdict.println("valid");
            } catch (SAXException e) {
                verdict.println("invalid\t" + e.getMessage().replaceAll("[\\r\\n]+", " "));
            }
        }
    }
}

import java.io.*;
import java.nio.file.*;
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

// Use the JDK's XSD 1.0 implementation, independent of both Rust and the generator.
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

    public static void main(String[] args) throws Exception {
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
        Path numbers = Files.createDirectories(Path.of(args[1]).resolveSibling("decimals"));
        int index = 0;
        Schema schema = null;
        String previous = "";
        for (String line : Files.readAllLines(Path.of(args[1]))) {
            String[] row = line.split("\t");
            if (!previous.equals(row[0])) {
                schema = factory.newSchema(new File(row[0]));
                previous = row[0];
            }
            Validator validator = schema.newValidator();
            validator.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "");
            validator.setProperty(XMLConstants.ACCESS_EXTERNAL_DTD, "");
            Path data = numbers.resolve((index++) + ".tsv");
            try {
                Document document = parser.parse(new File(row[1]));
                Document original = (Document)document.cloneNode(true);
                DOMResult result = new DOMResult(document);
                validator.validate(new DOMSource(document), result);
                values(original, document, data);
                System.out.println("valid");
            } catch (SAXException e) {
                System.out.println("invalid\t" + e.getMessage().replaceAll("[\\r\\n]+", " "));
            }
        }
    }
}

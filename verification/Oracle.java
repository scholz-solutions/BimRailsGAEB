import java.io.*;
import java.nio.file.*;
import javax.xml.XMLConstants;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.xml.sax.SAXException;
import org.xml.sax.SAXParseException;
import org.xml.sax.helpers.DefaultHandler;

// Use the JDK's XSD 1.0 implementation, independent of both Rust and the generator.
class Oracle {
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
            try {
                validator.validate(new StreamSource(new File(row[1])));
                System.out.println("valid");
            } catch (SAXException e) {
                System.out.println("invalid\t" + e.getMessage().replaceAll("[\\r\\n]+", " "));
            }
        }
    }
}

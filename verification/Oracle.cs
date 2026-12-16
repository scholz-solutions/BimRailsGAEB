#:property PublishAot=false
using System.Text;
using System.Text.Json;
using System.Xml;
using System.Xml.Schema;

Console.InputEncoding = Console.OutputEncoding = new UTF8Encoding(false);
var schemas = new Dictionary<string, XmlSchemaSet>();
while (Console.ReadLine() is string line)
{
    var request = JsonSerializer.Deserialize<string[]>(line)!;
    if (!schemas.TryGetValue(request[0], out var set))
    {
        set = new XmlSchemaSet { XmlResolver = new LocalSchemas() };
        set.ValidationEventHandler += (_, e) => throw e.Exception;
        // The 2007 signature import contains an unused DTD.
        using var source = XmlReader.Create(request[0], new XmlReaderSettings
            { XmlResolver = null, DtdProcessing = DtdProcessing.Ignore });
        set.Add(null, source);
        set.Compile();
        if (!set.IsCompiled) throw new InvalidDataException(request[0]);
        schemas.Add(request[0], set);
    }
    // A document of hundreds of megabytes comes as a path instead of base64
    // (no colon in that alphabet), so it is read as a stream.
    Func<Stream> open = request[1].StartsWith("file:", StringComparison.Ordinal)
        ? () => File.OpenRead(request[1]["file:".Length..])
        : Bytes(Convert.FromBase64String(request[1]));
    List<string[]>? fields;
    using (var input = open()) fields = Validate(set, input);
    if (fields != null && !Decodable(open)) fields = null;
    Console.WriteLine(JsonSerializer.Serialize(fields));
}

static Func<Stream> Bytes(byte[] bytes) => () => new MemoryStream(bytes, writable: false);

// XmlReader never flushes its decoder, so it drops an incomplete multibyte
// sequence at the end of the input instead of reporting it. XML 1.0 §4.3.3
// makes any byte sequence that is not legal in the encoding a fatal error, so
// the whole input is decoded again, strictly and with a final flush.
static bool Decodable(Func<Stream> open)
{
    Encoding declared;
    using (var head = new XmlTextReader(open()) { DtdProcessing = DtdProcessing.Prohibit, XmlResolver = null })
    {
        head.Read();
        declared = head.Encoding ?? Encoding.UTF8;
    }
    var decoder = Encoding.GetEncoding(declared.CodePage,
        EncoderFallback.ExceptionFallback, DecoderFallback.ExceptionFallback).GetDecoder();
    var buffer = new byte[1 << 16];
    var chars = new char[declared.GetMaxCharCount(buffer.Length)];
    using var input = open();
    try
    {
        int read;
        do
        {
            read = input.Read(buffer, 0, buffer.Length);
            decoder.GetChars(buffer, 0, read, chars, 0, flush: read == 0);
        } while (read > 0);
    }
    catch (DecoderFallbackException) { return false; }
    return true;
}

static List<string[]>? Validate(XmlSchemaSet set, Stream raw)
{
    var settings = new XmlReaderSettings {
        ValidationType = ValidationType.Schema, Schemas = set, XmlResolver = null,
        DtdProcessing = DtdProcessing.Prohibit,
        ValidationFlags = XmlSchemaValidationFlags.ProcessIdentityConstraints
    };
    var fields = new List<string[]>();
    var text = new StringBuilder();
    string? name = null;
    try
    {
        using var reader = XmlReader.Create(raw, settings);
        while (reader.Read())
        {
            if (reader.NodeType == XmlNodeType.Element)
            {
                if (reader.Depth == 0 && reader.SchemaInfo?.SchemaElement == null) return null;
                if (reader.SchemaInfo?.SchemaType?.Datatype?.TypeCode == XmlTypeCode.Decimal)
                {
                    name = reader.LocalName;
                    text.Clear();
                }
            }
            else if (name != null && reader.NodeType == XmlNodeType.EndElement)
            {
                fields.Add([name, text.ToString()]);
                name = null;
            }
            else if (name != null && reader.NodeType != XmlNodeType.Comment &&
                     reader.NodeType != XmlNodeType.ProcessingInstruction) text.Append(reader.Value);
        }
    }
    catch (XmlSchemaValidationException) { return null; }
    catch (XmlException) { return null; }
    return fields;
}

sealed class LocalSchemas : XmlUrlResolver
{
    public override object? GetEntity(Uri uri, string? role, Type? type)
    {
        if (!uri.IsFile || uri.IsUnc) throw new XmlException("Nonlocal XSD dependency");
        return base.GetEntity(uri, role, type);
    }
}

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
    using Stream input = request[1].StartsWith("file:", StringComparison.Ordinal)
        ? File.OpenRead(request[1]["file:".Length..])
        : new MemoryStream(Convert.FromBase64String(request[1]));
    Console.WriteLine(JsonSerializer.Serialize(Validate(set, input)));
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

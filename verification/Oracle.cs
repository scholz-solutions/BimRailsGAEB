#:property PublishAot=false

using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Numerics;
using System.Text;
using System.Xml;
using System.Xml.Schema;

Console.OutputEncoding = new UTF8Encoding(false);
CultureInfo.CurrentCulture = CultureInfo.InvariantCulture;
var manifest = args[0];
var output = manifest + ".data";
Directory.CreateDirectory(Path.Combine(output, "decimals"));
Directory.CreateDirectory(Path.Combine(output, "locations"));
string? previous = null;
XmlSchemaSet? schemas = null;
int index = 0;
foreach (var line in File.ReadLines(manifest))
{
    var row = line.Split('\t');
    if (row[0] != previous)
    {
        previous = row[0];
        schemas = Compile(previous);
    }
    Console.WriteLine(Validate(schemas!, row, $"{index++}.tsv"));
}

static XmlSchemaSet Compile(string source)
{
    var set = new XmlSchemaSet { XmlResolver = new LocalSchemas() };
    set.ValidationEventHandler += (_, e) => throw e.Exception;
    // The W3C signature XSD shipped with GAEB 3.1 contains an unused DTD.
    using var reader = XmlReader.Create(source, new XmlReaderSettings
    {
        XmlResolver = null, DtdProcessing = DtdProcessing.Ignore
    });
    set.Add(null, reader);
    set.Compile();
    if (!set.IsCompiled) throw new InvalidDataException(source);
    return set;
}

string Validate(XmlSchemaSet set, string[] row, string file)
{
    var settings = new XmlReaderSettings
    {
        ValidationType = ValidationType.Schema,
        Schemas = set,
        XmlResolver = null,
        DtdProcessing = DtdProcessing.Prohibit,
        ValidationFlags = XmlSchemaValidationFlags.ProcessIdentityConstraints
    };
    bool lexical = row[5] == "lexical", types = row[5] == "type-invalid";
    var positioned = row[5] is "mixed-text" or "extra-attributes";
    var runs = new List<string>();
    var errors = new SortedSet<int>();
    var expected = new SortedSet<int>();
    int opening = 0;
    XmlSchemaException? first = null;
    bool forbidden = false;
    settings.ValidationEventHandler += (_, e) =>
    {
        first ??= e.Exception;
        if (positioned) runs.Add($"{e.Exception.LineNumber}\t{e.Exception.LinePosition}");
        if (lexical) errors.Add(opening);
        if (types) errors.Add(e.Exception.LineNumber);
    };

    var fields = new List<string>();
    string? name = null;
    var text = new StringBuilder();
    try
    {
        using var reader = XmlReader.Create(row[1], settings);
        var info = (IXmlLineInfo)reader;
        while (reader.Read())
        {
            switch (reader.NodeType)
            {
                case XmlNodeType.Element:
                    opening = info.LinePosition - 1;
                    if (lexical && info.LineNumber != 1)
                        throw new InvalidDataException(row[1]);
                    if (reader.Depth == 0 && reader.SchemaInfo?.SchemaElement == null)
                        return "invalid\tUndeclared document element";
                    if (row[5] == "conversion" && first != null && !forbidden)
                        forbidden = UndeclaredAttribute(reader, first);
                    if (reader.HasAttributes && !Hints(reader))
                        return "invalid\tInvalid schema location URI";
                    if (reader.SchemaInfo?.SchemaType?.Datatype?.TypeCode == XmlTypeCode.Decimal)
                    {
                        name = reader.LocalName;
                        text.Clear();
                    }
                    break;
                case XmlNodeType.Text:
                case XmlNodeType.CDATA:
                case XmlNodeType.Whitespace:
                case XmlNodeType.SignificantWhitespace:
                    if (lexical && reader.Value == "!invalid!") expected.Add(opening);
                    if (name != null) text.Append(reader.Value);
                    break;
                case XmlNodeType.EndElement:
                    if (name != null)
                    {
                        if (first == null) fields.Add(Number(name, text.ToString()));
                        name = null;
                    }
                    break;
            }
        }
    }
    catch (XmlException e) when (!lexical && !types)
    {
        return Invalid(e);
    }
    if (positioned)
    {
        if (runs.Count != (row[5] == "mixed-text" ? 4 : 6)) throw new InvalidDataException(row[1]);
        File.WriteAllLines(Path.Combine(output, "locations", file), runs);
    }
    if (types || lexical)
    {
        if (types) expected.UnionWith(Enumerable.Range(2, int.Parse(row[4])));
        if (expected.Count == 0 || !errors.SetEquals(expected))
            throw new InvalidDataException($"Incorrect error locations in {row[1]}");
        if (lexical)
            File.WriteAllLines(Path.Combine(output, "locations", file), errors.Select(c => $"1\t{c}"));
        return lexical ? $"invalid\t{errors.Count} invalid values" : "invalid";
    }
    if (forbidden) return "invalid\tforbidden";
    if (first != null) return Invalid(first);
    File.WriteAllLines(Path.Combine(output, "decimals", file), fields);
    return "valid";
}

static string Invalid(Exception e) => "invalid\t" + e.Message.ReplaceLineEndings(" ").Replace('\t', ' ');

static bool UndeclaredAttribute(XmlReader reader, XmlSchemaException first)
{
    var info = (IXmlLineInfo)reader;
    bool missing = false;
    while (reader.MoveToNextAttribute())
        if (first.LineNumber == info.LineNumber && first.LinePosition == info.LinePosition
            && reader.NamespaceURI != XmlSchema.InstanceNamespace
            && reader.SchemaInfo?.SchemaAttribute == null)
            missing = true;
    reader.MoveToElement();
    return missing;
}

static string Number(string name, string text)
{
    // System.Decimal can silently round beyond 28 fractional digits.
    string value = text.Trim();
    int dot = value.IndexOf('.');
    int scale = dot < 0 ? 0 : value.Length - dot - 1;
    var n = BigInteger.Parse(value.Replace(".", ""), CultureInfo.InvariantCulture);
    var digits = BigInteger.Abs(n).ToString(CultureInfo.InvariantCulture).PadLeft(scale + 1, '0');
    if (scale > 0) digits = digits.Insert(digits.Length - scale, ".");
    if (n.Sign < 0) digits = "-" + digits;
    string raw = text.Replace("\r", "\\r").Replace("\n", "\\n").Replace("\t", "\\t");
    return $"{name}\t{raw}\t{digits}";
}

static bool Hints(XmlReader reader)
{
    // XmlReader ignores schema locations when external resolution is disabled.
    var locations = reader.GetAttribute("schemaLocation", XmlSchema.InstanceNamespace);
    var local = reader.GetAttribute("noNamespaceSchemaLocation", XmlSchema.InstanceNamespace);
    return (locations == null || locations.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries).All(ValidUri))
        && (local == null || ValidUri(local.Trim()));
}

static bool ValidUri(string value)
{
    // XSD 1.0 Datatypes §3.2.17, XLink §5.4.
    var escaped = new StringBuilder();
    foreach (var rune in value.EnumerateRunes())
    {
        string c = rune.ToString();
        escaped.Append(rune.Value is < 33 or > 126 || "\"<>\\^\u0060{|}".Contains(c)
            ? Uri.EscapeDataString(c) : c);
    }
    return Uri.IsWellFormedUriString(escaped.ToString(), UriKind.RelativeOrAbsolute);
}

sealed class LocalSchemas : XmlUrlResolver
{
    public override object? GetEntity(Uri absoluteUri, string? role, Type? ofObjectToReturn)
    {
        if (!absoluteUri.IsFile || absoluteUri.IsUnc)
            throw new XmlException("Only local schema dependencies are allowed");
        return base.GetEntity(absoluteUri, role, ofObjectToReturn);
    }
}

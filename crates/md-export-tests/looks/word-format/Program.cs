// Says what is wrong with each Word file of a folder by the rules of the format: its name, the part, the element and the mistake.
using DocumentFormat.OpenXml;
using DocumentFormat.OpenXml.Packaging;
using DocumentFormat.OpenXml.Validation;

// The first that knows all that we write, and the newest.
FileFormatVersions[] versions = [FileFormatVersions.Office2010, FileFormatVersions.Microsoft365];
var validators = versions.Select(version => new OpenXmlValidator(version)).ToArray();
var files = Directory.GetFiles(args[0], "*.docx");
foreach (var path in files.Order())
{
    var name = Path.GetFileNameWithoutExtension(path);
    foreach (var mistake in Mistakes(path).Distinct())
        Console.WriteLine($"{name}: {mistake.ReplaceLineEndings(" ")}");
}
Console.WriteLine($"{files.Length} files");

List<string> Mistakes(string path)
{
    try
    {
        using var file = WordprocessingDocument.Open(path, false);
        return validators
            .SelectMany(validator => validator.Validate(file))
            .Select(error => $"{error.Part?.Uri} {error.Path?.XPath}: {error.Description}")
            .ToList();
    }
    catch (Exception error) // of many kinds, for a file that cannot be read
    {
        return [error.Message];
    }
}

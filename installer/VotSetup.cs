using System;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Security.Cryptography;
using System.Windows.Forms;

internal static class VotSetup
{
    private const string Title = "VOT для Stream Tube";

    [STAThread]
    private static int Main(string[] args)
    {
        bool test = args.Length == 2 && args[0] == "--test-install";
        try
        {
            string target = test ? args[1] : PickStreamTube();
            if (target == null) return 0;
            string backup = Install(target);
            if (!test)
            {
                string message = "VOT готов. Открой Stream Tube и выбери ⚙ → Озвучка (VOT) → Язык озвучки.";
                if (backup != null) message += "\n\nРезервная копия: " + Path.GetFileName(backup);
                MessageBox.Show(message, Title, MessageBoxButtons.OK, MessageBoxIcon.Information);
            }
            return 0;
        }
        catch (Exception error)
        {
            if (!test)
                MessageBox.Show(error.Message, Title, MessageBoxButtons.OK, MessageBoxIcon.Error);
            return 1;
        }
    }

    private static string FindCandidate(string setupDir, string localAppData)
    {
        string standard = String.IsNullOrEmpty(localAppData) ? null :
            Path.Combine(localAppData, "Programs", "Stream Tube");
        foreach (string directory in new[] { setupDir, standard })
        {
            if (String.IsNullOrEmpty(directory)) continue;
            string path = Path.Combine(directory, "streamtube.exe");
            if (!File.Exists(path) || !File.Exists(Path.Combine(directory, "libmpv-2.dll"))) continue;
            try { if (Supported(Hash(path))) return path; }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
        }
        return null;
    }

    private static string PickStreamTube()
    {
        Application.EnableVisualStyles();
        string candidate = FindCandidate(AppDomain.CurrentDomain.BaseDirectory,
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData));
        if (candidate != null)
        {
            var answer = MessageBox.Show("Добавить VOT в эту копию Stream Tube?\n\n" + candidate +
                "\n\nЧтобы выбрать другую копию, нажми «Нет».", Title,
                MessageBoxButtons.YesNoCancel, MessageBoxIcon.Question);
            if (answer == DialogResult.Yes) return candidate;
            if (answer == DialogResult.Cancel) return null;
        }
        using (var dialog = new OpenFileDialog())
        {
            dialog.Title = "Выбери streamtube.exe в папке Stream Tube 1.2.5";
            dialog.Filter = "Stream Tube (streamtube.exe)|streamtube.exe";
            dialog.FileName = "streamtube.exe";
            dialog.CheckFileExists = true;
            return dialog.ShowDialog() == DialogResult.OK ? dialog.FileName : null;
        }
    }

    private static bool Supported(string hash)
    {
        const string Vot100 = "bcb27b77b993419f51c24604d7fc9c36b5af4abaa35b3c737410e0ab4e6ca1e7";
        const string Vot110 = "0bfb3bc84a0a04f788e0715769840bfc7ae3312e5161e2084c7875e844b65361";
        const string Vot120 = "4fe440e5dd3837223994cae4cea799461d113cf10c8c42f123c56ead95d924cc";
        return hash == PayloadInfo.OriginalHash || hash == PayloadInfo.AppHash ||
            hash == Vot100 || hash == Vot110 || hash == Vot120;
    }

    private static string Install(string target)
    {
        target = Path.GetFullPath(target);
        string directory = Path.GetDirectoryName(target);
        if (!Path.GetFileName(target).Equals("streamtube.exe", StringComparison.OrdinalIgnoreCase) ||
            !File.Exists(target) || !File.Exists(Path.Combine(directory, "libmpv-2.dll")))
            throw new InvalidOperationException("Выбери streamtube.exe из папки Stream Tube 1.2.5 для Windows рядом с libmpv-2.dll.");
        string original = Hash(target);
        if (!Supported(original))
            throw new InvalidOperationException("Этот файл отличается от официального Stream Tube 1.2.5 для Windows x64. Выбери исходную установленную или переносимую версию 1.2.5.");

        string node = Path.Combine(directory, "node.exe");
        bool hasNode = File.Exists(node);
        if (hasNode && Hash(node) != PayloadInfo.NodeHash)
            throw new InvalidOperationException("В папке уже есть другой node.exe. Выбери чистую копию Stream Tube 1.2.5.");
        if (original == PayloadInfo.AppHash && hasNode) return null;

        foreach (Process instance in Process.GetProcessesByName("streamtube"))
        {
            using (instance)
            {
                string processPath = null;
                try { processPath = instance.MainModule.FileName; }
                catch (System.ComponentModel.Win32Exception) { }
                catch (InvalidOperationException) { }
                if (String.Equals(processPath, target, StringComparison.OrdinalIgnoreCase))
                    throw new InvalidOperationException("Закрой Stream Tube и запусти установщик снова.");
            }
        }

        string suffix = Guid.NewGuid().ToString("N");
        string stagedNode = Path.Combine(directory, ".vot-" + suffix + ".node");
        string stagedApp = Path.Combine(directory, ".vot-" + suffix + ".app");
        string backup = Path.Combine(directory, "streamtube.exe.pre-vot-" + suffix.Substring(0, 8) + ".bak");
        bool addedNode = false;
        try
        {
            if (!hasNode) Stage("node.gz", stagedNode, PayloadInfo.NodeHash);
            if (original != PayloadInfo.AppHash) Stage("streamtube.gz", stagedApp, PayloadInfo.AppHash);
            if (Hash(target) != original)
                throw new InvalidOperationException("Stream Tube изменился во время установки. Запусти установщик снова.");
            if (!hasNode)
            {
                File.Move(stagedNode, node);
                addedNode = true;
            }
            if (original == PayloadInfo.AppHash) return null;

            File.Replace(stagedApp, target, backup, true);
            return backup;
        }
        catch
        {
            if (addedNode && File.Exists(target) && Hash(target) == original) TryDelete(node);
            throw;
        }
        finally
        {
            TryDelete(stagedNode);
            TryDelete(stagedApp);
        }
    }

    private static void TryDelete(string path)
    {
        try { File.Delete(path); }
        catch (IOException) { }
        catch (UnauthorizedAccessException) { }
    }

    private static void Stage(string name, string output, string expectedHash)
    {
        using (Stream payload = Assembly.GetExecutingAssembly().GetManifestResourceStream(name))
        using (var compressed = new GZipStream(payload, CompressionMode.Decompress))
        using (var file = new FileStream(output, FileMode.CreateNew, FileAccess.Write, FileShare.None))
            compressed.CopyTo(file);
        if (Hash(output) != expectedHash) throw new IOException("Проверка встроенных файлов не прошла.");
    }

    private static string Hash(string file)
    {
        using (var sha = SHA256.Create())
        using (var input = File.OpenRead(file))
            return BitConverter.ToString(sha.ComputeHash(input)).Replace("-", "").ToLowerInvariant();
    }
}

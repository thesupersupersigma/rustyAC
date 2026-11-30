// SPDX-License-Identifier: GPL-3.0-or-later

// The launcher's controls window (AC.Launcher.Controls.ControllerSetupSlimDX, WPF and SlimDX) as it
// is, in a window off the screen, driven by a script: each line is one thing a player does (click a
// box, press a key, move a slider, pick a preset) or one thing the stand-in devices do
// (standin/standin.c). After each line the window's whole state and the files it changed go to the
// transcript, which rustyac-launcher's example `controls` writes too. See docs/platforms.md 16.

using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Threading;

static class Controls
{
    const BindingFlags Mine = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance;

    [DllImport("kernel32", CharSet = CharSet.Unicode)] static extern IntPtr LoadLibraryW(string name);

    [DllImport("user32")] static extern uint MapVirtualKey(uint code, uint type);

    static FrameworkElement setup;
    static Type setupType;
    static readonly List<FrameworkElement> boxes = new List<FrameworkElement>();
    static readonly List<Slider> sliders = new List<Slider>();
    static readonly List<CheckBox> checks = new List<CheckBox>();
    static readonly List<FrameworkElement> ranges = new List<FrameworkElement>();
    static readonly List<FrameworkElement> lists = new List<FrameworkElement>();
    static readonly List<string> devices = new List<string>();
    static string pad, fakeFile, cfg;
    static readonly Dictionary<string, string> files = new Dictionary<string, string>();

    static object Prop(object o, string name) => o.GetType().GetProperty(name, Mine).GetValue(o);
    static object Field(object o, string name) => o.GetType().GetField(name, Mine).GetValue(o);
    static object Call(object o, string name, params object[] args) => o.GetType().GetMethods(Mine).First(m => m.Name == name && m.GetParameters().Length == args.Length).Invoke(o, args);
    static T Named<T>(string name) where T : class => (T)(object)setup.FindName(name);

    public static void Run(Assembly launcher, string docs, string standin, string script, string outFile)
    {
        Exception failed = null;
        var thread = new System.Threading.Thread(() =>
        {
            try { Window(launcher, docs, standin, script, outFile); }
            catch (Exception e) { failed = e; }
        });
        thread.SetApartmentState(System.Threading.ApartmentState.STA);
        thread.Start();
        thread.Join();
        if (failed != null) throw new Exception("the controls window: " + failed);
    }

    static void Window(Assembly launcher, string docs, string standin, string script, string outFile)
    {
        fakeFile = docs + "fake_input.txt";
        cfg = docs + "cfg\\";
        Environment.SetEnvironmentVariable("RUSTYAC_FAKE_INPUT", fakeFile);
        foreach (string dll in new[] { "dinput8.dll", "xinput1_3.dll" })
            if (LoadLibraryW(standin + "\\" + dll) == IntPtr.Zero) throw new Exception("cannot load " + standin + "\\" + dll);
        // the launcher's thread has a culture of its own that the window's constructor may change
        System.Threading.Thread.CurrentThread.CurrentCulture = (CultureInfo)CultureInfo.GetCultureInfo("en-US").Clone();
        Type appType = launcher.GetType("AC.Launcher.App", true);
        object app = Activator.CreateInstance(appType);
        appType.GetField("LangDict").SetValue(app, Activator.CreateInstance(launcher.GetType("AC.Launcher.Utility.LanguageDictionary") ?? appType.GetField("LangDict").FieldType));
        ((Application)app).ShutdownMode = ShutdownMode.OnExplicitShutdown;

        Window window = null;
        using (var transcript = new StreamWriter(outFile, false, new UTF8Encoding(false)))
        {
            transcript.NewLine = "\n";
            foreach (string raw in File.ReadAllLines(script, Encoding.UTF8))
            {
                string line = raw.TrimEnd('\r');
                if (line.Length == 0 || line[0] == '#') continue;
                string[] w = line.Split(' ');
                string rest = line.Length > w[0].Length ? line.Substring(w[0].Length + 1) : "";
                transcript.WriteLine("== " + line);
                if (Device(w, rest)) continue;
                if (w[0] == "OPEN")
                {
                    setupType = launcher.GetType("AC.Launcher.Controls.ControllerSetupSlimDX", true);
                    setup = (FrameworkElement)Activator.CreateInstance(setupType);
                    // the window's own timer must not poll: the script's TICK does
                    setupType.GetField("_pollingtimer", Mine).SetValue(setup, new DispatcherTimer { Interval = TimeSpan.FromDays(1) });
                    var handler = setupType.GetEvent("ControlsError");
                    Action<string> error = text => transcript.WriteLine("error " + Escape(text));
                    handler.AddEventHandler(setup, Wrap(handler.EventHandlerType, error));
                    window = new Window { Left = -6000, Top = -6000, Width = 1280, Height = 800, ShowInTaskbar = false, ShowActivated = false, WindowStyle = WindowStyle.None, Content = setup };
                    window.Show();
                    Pump();
                    // ContentRendered
                    Call(setup, "SetAssignmentBoxes", true);
                    Walk(setup);
                }
                else
                {
                    try { Act(w, rest); }
                    catch (TargetInvocationException e) { transcript.WriteLine("thrown " + e.InnerException.GetType().Name); }
                }
                Pump();
                State(transcript);
                transcript.Flush();
            }
        }
        if (window != null) window.Close();
    }

    // A handler (object, ControllerErrorEventHandlerArgs) that hands on ErrorMessage.
    static Delegate Wrap(Type type, Action<string> to)
    {
        var p = type.GetMethod("Invoke").GetParameters().Select(x => System.Linq.Expressions.Expression.Parameter(x.ParameterType)).ToArray();
        var message = p[1].Type.GetMember("ErrorMessage")[0];
        var body = System.Linq.Expressions.Expression.Invoke(System.Linq.Expressions.Expression.Constant(to), System.Linq.Expressions.Expression.MakeMemberAccess(p[1], message));
        return System.Linq.Expressions.Expression.Lambda(type, body, p).Compile();
    }

    static void Pump() => Dispatcher.CurrentDispatcher.Invoke(DispatcherPriority.ApplicationIdle, (Action)(() => { }));

    // The stand-in devices: DEV <line of standin.c>, UNPLUG n, AXIS n i value, BTN n i 0|1, HAT n value, PAD n|-
    static bool Device(string[] w, string rest)
    {
        string[] f = w.Length > 1 && int.TryParse(w[1], out int n) && n < devices.Count && n >= 0 && w[0] != "PAD" && w[0] != "DEV" ? devices[n].Split('|') : null;
        switch (w[0])
        {
            case "DEV": devices.Add(rest); break;
            case "UNPLUG": devices.RemoveAt(int.Parse(w[1])); break;
            case "AXIS":
                string[] v = f[7].Split(',');
                v[int.Parse(w[2])] = w[3];
                f[7] = string.Join(",", v);
                devices[int.Parse(w[1])] = string.Join("|", f);
                break;
            case "BTN":
                var pressed = f[8].Split(new[] { ',' }, StringSplitOptions.RemoveEmptyEntries).ToList();
                pressed.Remove(w[2]);
                if (w[3] == "1") pressed.Add(w[2]);
                f[8] = string.Join(",", pressed);
                devices[int.Parse(w[1])] = string.Join("|", f);
                break;
            case "HAT": f[9] = w[2]; devices[int.Parse(w[1])] = string.Join("|", f); break;
            case "PAD": pad = w[1] == "-" ? null : w[1]; break;
            default: return false;
        }
        File.WriteAllLines(fakeFile, devices.Select(d => "dev " + d).Concat(pad == null ? new string[0] : new[] { "pad " + pad }));
        return true;
    }

    // Every part of the window, in the XAML's order.
    static void Walk(DependencyObject o)
    {
        string type = o.GetType().Name;
        if (type == "WizardControl") return;
        if (type == "ControllerAssignmentBox") { boxes.Add((FrameworkElement)o); return; }
        if (type == "RangeSlider") { ranges.Add((FrameworkElement)o); return; }
        if (type == "ControllerConfigList") { lists.Add((FrameworkElement)o); return; }
        if (type == "GameControllerControl") return;
        if (o is Slider s) { sliders.Add(s); return; }
        if (o is CheckBox c) { checks.Add(c); return; }
        foreach (object child in LogicalTreeHelper.GetChildren(o))
            if (child is DependencyObject d) Walk(d);
    }

    static FrameworkElement Box(string section, string key) => boxes.First(b => (string)Prop(b, "IniSection") == section && (string)Prop(b, "IniKey") == key);

    // A drag of a slider's thumb: start, the moved value snapped as Slider does, the end.
    static void Drag(object owner, Slider s, double value)
    {
        Call(owner, "SliderDragStarted", s, new DragStartedEventArgs(0, 0));
        typeof(Slider).GetMethod("UpdateValue", Mine).Invoke(s, new object[] { value });
        Call(owner, "SliderDragCompleted", s, new DragCompletedEventArgs(0, 0, false));
    }

    static MouseButtonEventArgs Click() => new MouseButtonEventArgs(Mouse.PrimaryDevice, 0, MouseButton.Left) { RoutedEvent = Mouse.MouseDownEvent };

    static void Act(string[] w, string rest)
    {
        switch (w[0])
        {
            // TICK n: the 50 ms timer, n times
            case "TICK":
                for (int i = 0; i < int.Parse(w[1]); i++) Call(setup, "PollDevices", null, null);
                break;
            // the calibration wizard: its button, its two ways back, Apply
            case "WIZARD": if (((UIElement)setup.FindName("btnWizard")).IsEnabled) Call(setup, "WizardStartButtonClicked", null, Click()); break;
            case "WIZBACK":
                if (((UIElement)Wizard().FindName("BackButton")).Visibility == Visibility.Visible) Call(Wizard(), "WizardBackButtonClicked", null, Click());
                break;
            case "WIZEXIT": if (Wizard().Visibility == Visibility.Visible) Call(Wizard(), "WizardExitButtonClicked", null, Click()); break;
            case "WIZAPPLY": if (Wizard().Visibility == Visibility.Visible) Call(Wizard(), "SaveButtonMouseLeftButtonDown", null, Click()); break;
            case "METHOD":
                foreach (TabItem item in Named<TabControl>("ControllerTypes").Items)
                    if ((string)item.Tag == w[1]) item.IsSelected = true;
                break;
            // TAB <the tab control> <page>
            case "TAB": Named<TabControl>(w[1]).SelectedIndex = int.Parse(w[2]); break;
            case "CLICK": Call(setup, "AssignmentMouseDown", Box(w[1], w[2]), Click()); break;
            case "DELETE": Call(Box(w[1], w[2]), "BtnDeleteMouseDown", null, Click()); break;
            case "KEY":
                var args = new KeyEventArgs(Keyboard.PrimaryDevice, PresentationSource.FromVisual(setup), 0, (Key)Enum.Parse(typeof(Key), w[1])) { RoutedEvent = Keyboard.PreviewKeyDownEvent };
                Call(setup, "ControllerSetupKeyDown", setup, args);
                break;
            case "SYSKEY":
                var system = new KeyEventArgs(Keyboard.PrimaryDevice, PresentationSource.FromVisual(setup), 0, (Key)Enum.Parse(typeof(Key), w[1])) { RoutedEvent = Keyboard.PreviewKeyDownEvent };
                Call(system, "MarkSystem");
                Call(setup, "ControllerSetupKeyDown", setup, system);
                break;
            case "SLIDER": Drag(setup, sliders.First(s => s.Name == w[1]), double.Parse(w[2], CultureInfo.InvariantCulture)); break;
            // a click on the track or an arrow key: no drag
            case "STEP": typeof(Slider).GetMethod("UpdateValue", Mine).Invoke(sliders.First(s => s.Name == w[1]), new object[] { double.Parse(w[2], CultureInfo.InvariantCulture) }); break;
            case "RANGE":
                var range = ranges.First(r => r.Name == w[1]);
                Drag(range, (Slider)range.FindName(w[2] == "upper" ? "UpperSlider" : "LowerSlider"), double.Parse(w[3], CultureInfo.InvariantCulture));
                break;
            case "CHECK": checks.First(c => c.Name == w[1]).SetCurrentValue(System.Windows.Controls.Primitives.ToggleButton.IsCheckedProperty, w[2] == "1"); break;
            // KEYS: KeyInterop's key and the keyboard layout's character of every virtual key
            case "KEYS":
                for (int vk = 1; vk < 255; vk++)
                    Console.WriteLine("KEYS " + vk + " " + KeyInterop.KeyFromVirtualKey(vk) + " " + MapVirtualKey((uint)vk, 2));
                break;
            // PRESET <name> (the presets' list), SAVED <name>, SAVE <name>, SAVEOVER <name>, REMOVE <name>
            case "PRESET": Pick(Prefer(true), rest); Call(Prefer(true), "BtnLoad_MouseDown", null, Click()); break;
            case "SAVED": Pick(Prefer(false), rest); Call(Prefer(false), "BtnLoad_MouseDown", null, Click()); break;
            case "SAVE":
                var input = (TextBox)Prefer(false).FindName("InputBox");
                input.Text = rest;
                input.Tag = false;
                Call(Prefer(false), "BtnSave_MouseDown", null, Click());
                break;
            case "SAVEOVER": Pick(Prefer(false), rest); Call(Prefer(false), "BtnSave_MouseDown", null, Click()); break;
            case "REMOVE": Pick(Prefer(false), rest); Call(Prefer(false), "BtnDelete_MouseDown", null, Click()); break;
            default: throw new Exception("unknown step " + string.Join(" ", w));
        }
    }

    static FrameworkElement Prefer(bool presets) => lists.First(l => (bool)Prop(l, "PresetList") == presets);

    static void Pick(FrameworkElement list, string name)
    {
        var box = (ListBox)list.FindName("SavesList");
        box.SelectedItem = box.Items.Cast<object>().First(i => ((KeyValuePair<string, string>)i).Key == name);
    }

    static FrameworkElement Wizard() => (FrameworkElement)setup.FindName("Wizard");

    static string WizardLine()
    {
        var w = Wizard();
        Func<string, int> text = n => ((TabControl)((TabItem)w.FindName(n)).Parent).SelectedIndex;
        Func<string, bool> shown = n => ((UIElement)w.FindName(n)).Visibility == Visibility.Visible;
        var assigned = new List<string>();
        foreach (DictionaryEntry e in (IDictionary)Field(w, "Assignments"))
            assigned.Add(e.Key + "=" + (e.Value == null ? "-" : (e.Value.GetType().Name.Contains("Axis") ? "a" : "b") + Prop(e.Value, "Index") + "@" + Prop(e.Value, "ParentDeviceIndex")));
        assigned.Sort(StringComparer.Ordinal);
        Func<string, string> three = p => "[" + Prop(w, p + "Throttle") + ", " + Prop(w, p + "Brake") + ", " + Prop(w, p + "Clutch") + "]";
        return "wizard " + (w.Visibility == Visibility.Visible) + " " + Prop(w, "Stage") + " " + ((FrameworkElement)((TabControl)w.FindName("WizardTabs")).SelectedItem).Name
            + " " + text("TextSteeringMove") + " " + text("TextThrottle") + " " + text("TextSequentialUp")
            + " continue " + shown("ButtonContinue") + " back " + shown("BackButton") + " redo " + shown("TextRedoGears")
            + " degrees " + Prop(w, "WheelDegrees") + " " + new string(((TextBlock)w.FindName("TextDegreesValue")).Text.Where(char.IsDigit).ToArray()) + " " + Prop(w, "InvertSteering")
            + " min " + three("Min") + " max " + three("Max") + " " + string.Join(" ", assigned);
    }

    static string Escape(string s) => s.Replace("\\", "\\\\").Replace("\n", "\\n").Replace("\r", "\\r");
    static string Number(double v) => v.ToString("R", CultureInfo.InvariantCulture);

    static HashSet<string> last = new HashSet<string>();

    // The lines of the window's state that are new since the last step.
    static void State(TextWriter to)
    {
        var o = new StringWriter { NewLine = "\n" };
        All(o);
        var lines = o.ToString().Split(new[] { '\n' }, StringSplitOptions.RemoveEmptyEntries);
        foreach (string line in lines.Where(l => !last.Contains(l) || l.StartsWith("file "))) to.WriteLine(line);
        last = new HashSet<string>(lines);
    }

    static void All(TextWriter o)
    {
        o.WriteLine("text " + Escape(((TextBlock)setup.FindName("ControllerData")).Text));
        var tab = (TabItem)Named<TabControl>("ControllerTypes").SelectedItem;
        o.WriteLine("method " + (tab == null ? "-" : tab.Tag) + " wizard " + ((UIElement)setup.FindName("btnWizard")).IsEnabled);
        foreach (object d in (IEnumerable)Field(setup, "_gameControllers"))
            o.WriteLine("device " + Prop(d, "Index") + " " + ((ContentControl)((FrameworkElement)d).FindName("lbl_DeviceName")).Content + " " + ((IList)Field(d, "ListAxes")).Count + " " + ((IList)Field(d, "ListButtons")).Count + " " + ((IList)Field(d, "ListPOVs")).Count);
        foreach (var b in boxes)
        {
            object device = Prop(b, "AssignedDeviceObject");
            o.WriteLine("box " + Prop(b, "IniSection") + " " + Prop(b, "IniKey") + " |" + Prop(b, "DeviceObject") + "|" + Prop(b, "DeviceName") + "|" + Prop(b, "IniValue")
                + "|" + (bool)Prop(b, "Highlight") + "|" + (device != null) + "|" + Field(b, "_currentMarkerValue") + "|" + Prop(b, "Activity")
                + "|" + (bool)Prop(b, "ActivityMarkerHalf") + "|" + (bool)Prop(b, "Inverted") + "|" + ((UIElement)b.FindName("ClickToAssign")).Visibility);
        }
        foreach (var s in sliders) o.WriteLine("slider " + s.Name + " " + Number(s.Value));
        foreach (var c in checks) o.WriteLine("check " + c.Name + " " + c.IsChecked);
        foreach (var r in ranges)
            o.WriteLine("range " + r.Name + " " + Number((double)Prop(r, "LowerValue")) + " " + Number((double)Prop(r, "UpperValue")) + " " + Number(((Slider)r.FindName("LowerSlider")).Value) + " " + Number(((Slider)r.FindName("UpperSlider")).Value) + " " + r.IsEnabled);
        foreach (var l in lists)
            o.WriteLine("list " + ((bool)Prop(l, "PresetList") ? "presets" : "saved") + " " + string.Join("|", ((ListBox)l.FindName("SavesList")).Items.Cast<object>().Select(i => ((KeyValuePair<string, string>)i).Key)));
        o.WriteLine(WizardLine());
        foreach (string file in Directory.GetFiles(cfg, "*.ini", SearchOption.AllDirectories).OrderBy(f => f, StringComparer.Ordinal))
        {
            string name = file.Substring(cfg.Length);
            if (name != "controls.ini" && !name.StartsWith("controllers\\")) continue;
            string text = Encoding.GetEncoding(28591).GetString(File.ReadAllBytes(file));
            if (files.TryGetValue(name, out string old) && old == text) continue;
            files[name] = text;
            // the lines the file did not have before
            var had = new HashSet<string>((old ?? "").Split('\n'));
            o.WriteLine("file " + name + " " + text.Length);
            if (name == "controls.ini" || text.Length < 1500) foreach (string l in text.Split('\n').Where(l => !had.Contains(l))) o.WriteLine(" + " + name + ": " + Escape(l));
        }
        foreach (string name in files.Keys.Where(f => !File.Exists(cfg + f)).ToList())
        {
            files.Remove(name);
            o.WriteLine("gone " + name);
        }
    }
}

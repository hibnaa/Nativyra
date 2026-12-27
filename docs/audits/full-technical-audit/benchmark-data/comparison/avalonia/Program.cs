using System.Linq; using Avalonia; using Avalonia.Controls; using Avalonia.Controls.ApplicationLifetimes; using Avalonia.Themes.Fluent;
class App : Application {
  public override void Initialize() => Styles.Add(new FluentTheme());
  public override void OnFrameworkInitializationCompleted() {
    var row = new DockPanel { Margin = new Thickness(0, 8) };
    var b = new Button { Content = "Run", Margin = new Thickness(0, 0, 8, 0) }; DockPanel.SetDock(b, Dock.Left);
    row.Children.Add(b); row.Children.Add(new TextBox { Text = "text" });
    var root = new DockPanel { Margin = new Thickness(12) };
    var h = new TextBlock { Text = "Comparison", FontSize = 22 }; DockPanel.SetDock(h, Dock.Top); DockPanel.SetDock(row, Dock.Top);
    root.Children.Add(h); root.Children.Add(row);
    root.Children.Add(new ListBox { ItemsSource = Enumerable.Range(0, 10000).Select(i => $"Row {i}").ToArray() });
    ((IClassicDesktopStyleApplicationLifetime)ApplicationLifetime!).MainWindow = new Window { Title = "cmp", Width = 800, Height = 600, Content = root };
    base.OnFrameworkInitializationCompleted();
  }
}
static class P { [System.STAThread] static void Main(string[] a) => AppBuilder.Configure<App>().UsePlatformDetect().StartWithClassicDesktopLifetime(a); }

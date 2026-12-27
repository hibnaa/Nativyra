using System.Linq; using Microsoft.UI.Xaml; using Microsoft.UI.Xaml.Controls;
namespace Cmp;
public partial class App : Application {
  Window? w; public App() => InitializeComponent();
  protected override void OnLaunched(LaunchActivatedEventArgs e) {
    var g = new Grid { Padding = new Thickness(12), RowSpacing = 8 };
    for (int i = 0; i < 3; i++) g.RowDefinitions.Add(new RowDefinition { Height = i < 2 ? GridLength.Auto : new GridLength(1, GridUnitType.Star) });
    var row = new Grid { ColumnSpacing = 8 }; row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto }); row.ColumnDefinitions.Add(new ColumnDefinition());
    var t = new TextBox { Text = "text" }; Grid.SetColumn(t, 1); row.Children.Add(new Button { Content = "Run" }); row.Children.Add(t);
    var l = new ListView { ItemsSource = Enumerable.Range(0, 10000).Select(i => $"Row {i}").ToList() }; Grid.SetRow(row, 1); Grid.SetRow(l, 2);
    g.Children.Add(new TextBlock { Text = "Comparison", FontSize = 22 }); g.Children.Add(row); g.Children.Add(l);
    w = new Window { Title = "cmp", Content = g }; w.AppWindow.ResizeClient(new Windows.Graphics.SizeInt32(800, 600)); w.Activate();
  }
}

#Requires -Version 7.4
# Requires a Windows desktop session and a built gallery example.
param(
    [string]$Binary = (Join-Path $PSScriptRoot '../../../target/debug/mica-gallery.exe'),
    [switch]$AllSamples,
    [switch]$PerformanceOnly,
    [Parameter(DontShow)][string]$TestDesktop
)
$ErrorActionPreference = 'Stop'
$binary = (Resolve-Path -LiteralPath $Binary).Path
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
# UIA actions post to the window thread. Wait for a published snapshot,
# without retrying an action that might already have been accepted.
function Wait-Gallery([string]$Description, [scriptblock]$Probe, [switch]$PassThru, [int]$TimeoutMs = 2000) {
    $timer = [System.Diagnostics.Stopwatch]::StartNew()
    do {
        try {
            $observed = & $Probe
            if ($observed) {
                if ($PassThru) {return $observed}
                return
            }
        } catch [System.Windows.Automation.ElementNotAvailableException] {
            # A new projection can replace an element during a lookup.
        }
        Start-Sleep -Milliseconds 35
    } while ($timer.ElapsedMilliseconds -lt $TimeoutMs)
    throw "Timed out waiting for $Description"
}
function Find-GalleryItem([string]$Id) {
    $condition = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::AutomationIdProperty,$Id)
    $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants,$condition)
}
function Get-ItemById([string]$Id) {
    Wait-Gallery "element $Id" { Find-GalleryItem $Id } -PassThru
}
function Get-ActionPattern([string]$Id,[string]$Name) {
    $type = "System.Windows.Automation.$($Name)Pattern" -as [type]
    try {(Get-ItemById $Id).GetCurrentPattern($type::Pattern)} catch {throw "$Id failed $Name. $_"}
}
function Assert-SelectionGroup([string]$Id, [string]$Role, [string]$AbsentId) {
    $item = Get-ItemById $Id
    $pattern = $item.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern)
    $parent = $pattern.Current.SelectionContainer
    if (!$parent -or $parent.Current.ControlType.ProgrammaticName -ne "ControlType.$Role") {
        throw "$Id should belong to a $Role"
    }
    $walker = [System.Windows.Automation.TreeWalker]::RawViewWalker
    if (![System.Windows.Automation.Automation]::Compare($parent, $walker.GetParent($item))) {
        throw "$Id has a SelectionContainer different from its UIA parent"
    }
    $selection = $parent.GetCurrentPattern([System.Windows.Automation.SelectionPattern]::Pattern)
    $selected = $selection.Current.GetSelection()
    if ($selection.Current.CanSelectMultiple -or $selected.Length -ne 1 -or
        ![System.Windows.Automation.Automation]::Compare($item, $selected[0])) {
        throw "Expected $Id as the only selection in $Role"
    }
    $children = $parent.FindAll([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.Condition]::TrueCondition)
    $ids = @($children | ForEach-Object { $_.Current.AutomationId })
    if ($ids -notcontains $Id) {throw "$Role does not expose child $Id"}
    if ($AbsentId -and $ids -contains $AbsentId) {throw "Virtualized item $AbsentId is still exposed"}
}
function Assert-ButtonCount([int]$Expected) {
    Wait-Gallery "Demo(Result) showing $Expected button clicks" {
        $counter = Find-GalleryItem 'Demo(Result)'
        $counter -and $counter.Current.Name -eq "Button clicks: $Expected"
    }
}
function Wait-Selected([string]$Id) {
    $option = Get-ActionPattern $Id 'SelectionItem'
    Wait-Gallery "selection of $Id" { $option.Current.IsSelected }
}
function Set-GalleryFocus([string]$Id) {
    $item = Get-ItemById $Id
    $item.SetFocus()
    Wait-Gallery "focus on $Id" { $item.Current.HasKeyboardFocus }
    if ($TestDesktop -and [GalleryDesktop]::Focus($windowThread) -ne $h) {
        throw "Gallery window did not receive keyboard focus on $Id"
    }
}
function Assert-IsolatedDrag {
    [GalleryDesktop]::AssertPrivate($TestDesktop, $windowThread)
    if ([GalleryDesktop]::Capture($windowThread) -ne 0) { throw 'Unexpected initial Gallery capture' }
    $rect = (Get-ItemById 'Slider').Current.BoundingRectangle
    if ($rect.IsEmpty) { throw 'Slider has no visible bounds' }
    $y = [int]($rect.Top + $rect.Height / 2)
    $start = [GalleryDesktop]::ClientPoint($h, [int]($rect.Left + $rect.Width / 2), $y)
    $end = [GalleryDesktop]::ClientPoint($h, [int]($rect.Right + 8), $y)
    # Address only this HWND. Never move the system pointer or inject global input.
    if (![GalleryProbe]::PostMessage($h, 0x0201, 1, $start)) { throw 'Failed to post WM_LBUTTONDOWN' }
    try {
        Wait-Gallery 'Gallery mouse capture' { [GalleryDesktop]::Capture($windowThread) -eq $h }
        Start-Sleep -Milliseconds 150
        if (![GalleryProbe]::PostMessage($h, 0x0200, 1, $end)) { throw 'Failed to post WM_MOUSEMOVE' }
        Wait-Gallery 'drag beyond slider' { $old.Current.Value -eq 100 -and $number.Current.Value -eq '100' }
        if ([GalleryDesktop]::Capture($windowThread) -ne $h) { throw 'Lost capture while dragging' }
    } finally {
        if (![GalleryProbe]::PostMessage($h, 0x0202, 0, $end)) { throw 'Failed to post WM_LBUTTONUP' }
    }
    Wait-Gallery 'Gallery mouse release' { [GalleryDesktop]::Capture($windowThread) -eq 0 }
    'Verified native keyboard focus, mouse capture, slider drag and release on the private desktop'
}
function Open-Page([string]$Page) {
    (Get-ActionPattern "Page($Page)" 'SelectionItem').Select()
    Wait-Selected "Page($Page)"
}
function Assert-CommandSample([string]$Name) {
    switch ($Name) {
        'ToggleButton' {
            (Get-ActionPattern 'Demo(Toggle)' 'Toggle').Toggle()
            Wait-Gallery 'pin toggle' { (Find-GalleryItem 'Demo(Result)').Current.Name -eq 'Status: Pinned' }
            (Get-ActionPattern 'Demo(Dismiss)' 'Toggle').Toggle()
            Wait-Gallery 'disabled pin action' {
                $pin = Find-GalleryItem 'Demo(Toggle)'
                $pin -and !$pin.Current.IsEnabled
            }
            return
        }
        'DropDownButton' { $choice = 2; $expected = 'Sort by: Size' }
        'SplitButton' { $choice = 1; $expected = 'Applied color: Success' }
        'CommandBar' { $choice = 4; $expected = 'Last command: Share' }
        default { return }
    }
    $trigger = Get-ActionPattern 'Demo(Menu)' 'ExpandCollapse'
    $trigger.Expand()
    if ($Name -eq 'DropDownButton' -and (Get-ItemById 'Demo(Choice(3))').Current.IsEnabled) {
        throw 'Disabled sort option enabled'
    }
    (Get-ActionPattern "Demo(Choice($choice))" 'Invoke').Invoke()
    Wait-Gallery 'menu dismissed' { $trigger.Current.ExpandCollapseState -eq 'Collapsed' }
    if ($Name -eq 'SplitButton') { (Get-ActionPattern 'Demo(Add)' 'Invoke').Invoke() }
    Wait-Gallery $expected { (Find-GalleryItem 'Demo(Result)').Current.Name -eq $expected }
}

function Assert-ColorDialog {
    # Only interact with the Gallery's native dialog on the private desktop.
    function Open-ColorDialog {
        (Get-ActionPattern 'Hex' 'Invoke').Invoke()
        Wait-Gallery 'native color editor' {
            $dialog = [GalleryProbe]::FindWindow('#32770', 'Edit color')
            if ($dialog -eq 0) { return }
            [uint32]$dialogOwner = 0
            $tid = [GalleryProbe]::GetWindowThreadProcessId($dialog, [ref]$dialogOwner)
            if ($dialogOwner -ne $process.Id) { throw 'Unexpected color dialog owner' }
            [GalleryDesktop]::AssertPrivate($TestDesktop, $tid)
            if ([GalleryProbe]::GetDlgItem($dialog, 1001) -ne 0) { $dialog }
        } -PassThru
    }
    function Click-DialogButton([int]$Id) {
        # BM_CLICK runs the native button procedure without moving the pointer.
        $button = [GalleryProbe]::GetDlgItem($dialog, $Id)
        if ($button -eq 0 -or ![GalleryProbe]::PostMessage($button, 0x00F5, 0, 0)) {
            throw "Failed to click dialog button $Id"
        }
    }
    $alpha = Get-ActionPattern 'Channel(Alpha)' 'RangeValue'
    $alpha.SetValue(85)
    Wait-Gallery 'partial opacity' { $alpha.Current.Value -eq 85 }
    $dialog = Open-ColorDialog
    Wait-Gallery 'initial hex with alpha' { [GalleryProbe]::ReadField($dialog, 1001) -like '#55??????' }
    [GalleryProbe]::EditHex($dialog, '#xyz')
    Click-DialogButton 1
    Wait-Gallery 'invalid hex feedback' { [GalleryProbe]::ReadField($dialog, 1000) -eq 'Use six or eight hexadecimal digits.' }
    [GalleryProbe]::EditHex($dialog, '#00FF00')
    Click-DialogButton 1
    Wait-Gallery 'RGB commit preserving alpha' { (Find-GalleryItem 'Hex').Current.Name -eq '#5500FF00' }

    $dialog = Open-ColorDialog
    Wait-Gallery 'saved RGB value' { [GalleryProbe]::ReadField($dialog, 1001) -eq '#5500FF00' }
    [GalleryProbe]::EditHex($dialog, '#FF112233')
    Click-DialogButton 2
    Wait-Gallery 'color dialog dismissed' { [GalleryProbe]::FindWindow('#32770', 'Edit color') -eq 0 }
    if ((Get-ItemById 'Hex').Current.Name -ne '#5500FF00') { throw 'Cancel changed the color' }
}

function Assert-FolderTree {
    $walker = [System.Windows.Automation.TreeWalker]::RawViewWalker
    $branch = Get-ItemById 'Extra(Folder(0))'
    $tree = $walker.GetParent($branch)
    if ($tree.Current.ControlType.ProgrammaticName -ne 'ControlType.Tree' -or
        $branch.Current.ControlType.ProgrammaticName -ne 'ControlType.TreeItem') {
        throw 'Expected a workspace Tree with a TreeItem root'
    }
    # Exercise the row itself, independently of its separate disclosure arrow.
    $expansion = Get-ActionPattern 'Extra(Folder(0))' 'ExpandCollapse'
    if ($expansion.Current.ExpandCollapseState -ne 'Expanded') {throw 'Folder should start expanded'}
    $leafId = 'Extra(Folder(1))'
    Wait-Selected $leafId
    $expansion.Collapse()
    Wait-Gallery 'folder collapse and child removal' {
        $expansion.Current.ExpandCollapseState -eq 'Collapsed' -and !(Find-GalleryItem $leafId)
    }
    $expansion.Expand()
    Wait-Gallery 'expanded folder' { $expansion.Current.ExpandCollapseState -eq 'Expanded' }
    $leaf = Get-ItemById $leafId
    $selection = Get-ActionPattern $leafId 'SelectionItem'
    if ($leaf.Current.ControlType.ProgrammaticName -ne 'ControlType.TreeItem' -or
        (Get-ActionPattern $leafId 'ExpandCollapse').Current.ExpandCollapseState -ne 'LeafNode' -or
        ![System.Windows.Automation.Automation]::Compare($branch, $walker.GetParent($leaf)) -or
        ![System.Windows.Automation.Automation]::Compare($tree, $selection.Current.SelectionContainer) -or
        !$selection.Current.IsSelected) {
        throw 'Expected a selected leaf under its parent folder with the workspace Tree as selection owner'
    }
}
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class GalleryProbe {
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls,string title);
 [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr h,int cmd);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
 // Native EDIT controls may have no UIA Value provider on a private desktop.
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]
 static extern IntPtr SendMessageTimeout(IntPtr h,uint msg,IntPtr w,StringBuilder value,uint flags,uint ms,out IntPtr result);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]
 static extern IntPtr SendMessageTimeout(IntPtr h,uint msg,IntPtr w,IntPtr point,uint flags,uint ms,out IntPtr result);
 public static int CaptionHit(IntPtr h, int x, int y) {
     var point = (IntPtr)((y << 16) | (x & 0xffff));
     if (SendMessageTimeout(h, 0x0084, IntPtr.Zero, point, 2, 1000, out var hit) == IntPtr.Zero)
         throw new InvalidOperationException("WM_NCHITTEST timed out");
     return (int)hit;
 }
 public static string ReadField(IntPtr dialog, int id) {
     var text = new StringBuilder(128);
     if (SendMessageTimeout(GetDlgItem(dialog,id), 0x000D, (IntPtr)text.Capacity, text, 2, 1000, out _) == IntPtr.Zero)
         throw new InvalidOperationException("Cannot read dialog field");
     return text.ToString();
 }
 public static void EditHex(IntPtr dialog, string value) {
     if (SendMessageTimeout(GetDlgItem(dialog,1001), 0x000C, IntPtr.Zero, new StringBuilder(value), 2, 1000, out var ok) == IntPtr.Zero || ok == IntPtr.Zero)
         throw new InvalidOperationException("Cannot edit hex value");
 }
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
 [DllImport("user32.dll",EntryPoint="PostMessageW",ExactSpelling=true)] public static extern bool PostMessage(IntPtr h,uint msg,IntPtr w,IntPtr l);
}
'@

if ([GalleryProbe]::FindWindow('Mica.Window','Mica Gallery') -ne 0) { throw 'Gallery is already open' }
# Give the child its own library, independent of the user's favorites and history.
if ($TestDesktop) {
    # The observer owns this directory so it can clean up even on timeout.
    $profileDir = Join-Path ([IO.Path]::GetTempPath()) $TestDesktop
    $original = $env:LOCALAPPDATA
    try {
        $env:LOCALAPPDATA = $profileDir
        $process = [GalleryDesktop]::StartOnDesktop($TestDesktop, $binary)
    } finally {
        $env:LOCALAPPDATA = $original
    }
} else {
    $profileDir = Join-Path ([IO.Path]::GetTempPath()) ("gallery-test-" + [guid]::NewGuid())
    $process = Start-Process -FilePath $binary -WindowStyle Hidden -PassThru -Environment @{LOCALAPPDATA=$profileDir}
}
try {
    $null = $process.WaitForInputIdle(5000)
    $h=[GalleryProbe]::FindWindow('Mica.Window','Mica Gallery')
    [uint32]$owner=0
    $windowThread=[GalleryProbe]::GetWindowThreadProcessId($h,[ref]$owner)
    if($owner -ne $process.Id){throw 'Unexpected gallery window'}
    if ($TestDesktop) {
        [GalleryDesktop]::AssertPrivate($TestDesktop, $windowThread)
        "Gallery PID $owner verified on the same non-input desktop"
    }
    $null=[GalleryProbe]::ShowWindowAsync($h,4)
    for ($i=0; $i -lt 50; $i++) {
        $process.Refresh()
        $h = $process.MainWindowHandle
        if ($h -ne 0) {break}
        Start-Sleep -Milliseconds 100
    }
    if ($h -eq 0) {throw 'Gallery did not start'}
    if ($TestDesktop -and [GalleryProbe]::GetWindowThreadProcessId($h, [ref]$owner) -ne $windowThread) {
        throw 'Gallery changed window threads'
    }
    $root = [System.Windows.Automation.AutomationElement]::FromHandle($h)
    Wait-Selected 'Page(Home)'
    if ($PerformanceOnly) {
        Open-Page 'Performance'
        (Get-ActionPattern 'BenchScale(1)' 'SelectionItem').Select()
        Wait-Selected 'BenchScale(1)'
        (Get-ActionPattern 'Benchmark' 'Invoke').Invoke()
        Wait-Gallery 'performance report' {
            $status = Find-GalleryItem 'BenchStatus'
            $status -and $status.Current.Name -like 'Completed*150%'
        } -TimeoutMs 60000
        foreach ($index in 0..8) {
            $name = (Get-ItemById "BenchRow($index)").Current.Name
            if ($name -notmatch 'median ([0-9.]+) ms, P95 ([0-9.]+) ms, repainted ([0-9.]+)%') {
                throw "Missing benchmark metrics for row $index"
            }
            if ([double]$Matches[1] -le 0 -or [double]$Matches[2] -lt [double]$Matches[1]) {
                throw "Invalid timing in $name"
            }
            if (($index -in 1,4,6,8) -ne ([double]$Matches[3] -lt 100)) {throw "Invalid area in $name"}
            $name
        }
        (Get-ActionPattern 'BenchScale(0)' 'SelectionItem').Select()
        Wait-Selected 'BenchScale(0)'
        Wait-Gallery 'empty 100% report' { (Find-GalleryItem 'BenchStatus').Current.Name -like 'Ready*' }
        (Get-ActionPattern 'BenchScale(1)' 'SelectionItem').Select()
        Wait-Selected 'BenchScale(1)'
        Wait-Gallery 'saved 150% report' { (Find-GalleryItem 'BenchStatus').Current.Name -like 'Completed*150%' }
        if ($TestDesktop) {
            (Get-ActionPattern 'BenchTool(Inspector)' 'Invoke').Invoke()
            foreach ($key in 0x77,0x78,0x7B) {
                if (![GalleryProbe]::PostMessage($h,0x0100,$key,0)) {throw 'Inspector shortcut failed'}
            }
            foreach ($mode in 'Composition','Dc') {
                $id = "BenchTool(Renderer($mode))"
                (Get-ActionPattern $id 'SelectionItem').Select()
                Wait-Selected $id
            }
            (Get-ActionPattern 'BenchTool(Export)' 'Invoke').Invoke()
            Wait-Gallery 'performance CSV' { (Find-GalleryItem 'BenchTool(Report(7))').Current.Name -like 'Saved *' }
            $dataDir = Join-Path $profileDir 'FluentUiGallery'
            $csv = Get-ChildItem -LiteralPath $dataDir -Filter 'performance-*.csv' -File
            $data = @(Import-Csv -LiteralPath $csv.FullName)
            if (@($data | Where-Object source -eq 'offscreen').Length -ne 9) {throw 'Missing offscreen results'}
            $native = @($data | Where-Object source -eq 'window')
            if (!$native.Count -or $native.requested -notcontains 'Dc') {throw 'Missing native results'}
            $native | ForEach-Object {
                "Window $($_.scenario) $($_.adapter) $($_.samples) frames, P50 $($_.p50_ms) ms, CPU $($_.cpu_submit_p50_ms) ms"
            }
        }
        'Gallery performance page passed'
        return
    }
    Assert-SelectionGroup 'Page(Home)' 'Group'
    $query=Get-ActionPattern 'Search' 'Value'
    # A non-BMP character arrives as two UTF-16 code units on WM_CHAR.
    Set-GalleryFocus 'Search'
    if ($TestDesktop) {
        $box = (Get-ItemById 'Search').Current.BoundingRectangle
        $y = [int]($box.Top + $box.Height / 2)
        if ([GalleryProbe]::CaptionHit($h, $box.Left + $box.Width / 2, $y) -ne 1 -or
            [GalleryProbe]::CaptionHit($h, $box.Left - 40, $y) -ne 2) {
            throw 'Search must accept clicks while its adjacent title area drags the window'
        }
        # Escape belongs to the composing IME. The search must keep focus
        # and receive only the committed character that follows cancellation.
        $null = [GalleryProbe]::PostMessage($h,0x010D,0,0)
        $null = [GalleryProbe]::PostMessage($h,0x010F,0x4E2D,0x2000)
        $null = [GalleryProbe]::PostMessage($h,0x0100,27,0)
        $null = [GalleryProbe]::PostMessage($h,0x010E,0,0)
    }
    $null = [GalleryProbe]::PostMessage($h,0x0102,0xD83D,0)
    $null = [GalleryProbe]::PostMessage($h,0x0102,0xDE00,0)
    Wait-Gallery 'complete UTF-16 character' { $query.Current.Value -eq [char]::ConvertFromUtf32(0x1F600) }
    $query.SetValue('button')
    Wait-Gallery 'search value button' { $query.Current.Value -eq 'button' }
    $null = [GalleryProbe]::PostMessage($h,0x0100,13,0)
    Assert-ButtonCount 0
    $firstCounter = (Get-ItemById 'Demo(Result)').GetRuntimeId()
    $add = Get-ActionPattern 'Demo(Add)' 'Invoke'
    $add.Invoke()
    Assert-ButtonCount 1
    $add.Invoke()
    Assert-ButtonCount 2
    $star = Get-ActionPattern 'Star(0)' 'Toggle'
    $star.Toggle()
    Wait-Gallery 'Button added to favorites' { $star.Current.ToggleState -eq 'On' }
    (Get-ActionPattern 'Demo(Source)' 'ExpandCollapse').Expand()
    if ((Get-ItemById 'Demo(Code)').Current.Name -notmatch 'button\("Add"\)\.accent\(\)\.on_click\(') {throw 'Rust sample missing'}
    Assert-ButtonCount 2
    (Get-ActionPattern 'Back' 'Invoke').Invoke()
    Wait-Gallery 'restored search query after Back' { $query.Current.Value -eq 'button' }
    Open-Page 'Home'
    (Get-ActionPattern 'HomeTab(false)' 'SelectionItem').Select()
    Wait-Selected 'HomeTab(false)'
    if ((Get-ItemById 'Open(0)').Current.Name -ne 'Button') {throw 'Recent control missing'}
    (Get-ActionPattern 'HomeTab(true)' 'SelectionItem').Select()
    Wait-Selected 'HomeTab(true)'
    if ((Get-ItemById 'Open(0)').Current.Name -ne 'Button') {throw 'Favorite missing'}
    $library = Join-Path $profileDir 'FluentUiGallery/library.txt'
    if ((Get-Content -LiteralPath $library) -notcontains "favorite`tButton") {throw 'Favorite was not saved'}
    (Get-ActionPattern 'Open(0)' 'Invoke').Invoke()
    Assert-ButtonCount 0
    $newCounter = (Get-ItemById 'Demo(Result)').GetRuntimeId()
    if ([System.Windows.Automation.Automation]::Compare($firstCounter, $newCounter)) {
        throw 'Remounted counter reused the retired UIA identity'
    }
    Open-Page 'All'
    $links=$root.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition) |
        ForEach-Object { $_.Current.AutomationId } | Where-Object { $_ -match '^Open\(\d+\)$' }
    if ($links.Count -lt 32) {throw 'Missing control pages'}
    foreach ($mode in 'ListMode(true)', 'ListMode(false)') {
        (Get-ActionPattern $mode 'SelectionItem').Select()
        Wait-Selected $mode
        if ((Get-ItemById 'Open(0)').Current.Name -ne 'Button') { throw "Missing control in $mode" }
        if ($mode -eq 'ListMode(true)') {
            # The directory is alphabetical, independent of the catalog IDs.
            $first = Get-ItemById $links[0]
            $last = Get-ItemById $links[-1]
            (Get-ActionPattern $links[-1] 'ScrollItem').ScrollIntoView()
            Wait-Gallery 'last sample brought into view' { !$last.Current.IsOffscreen -and $first.Current.IsOffscreen }
            $null = [GalleryProbe]::PostMessage($h,0x020A,(360 -shl 16),0)
            Wait-Gallery 'wheel scroll away from the last sample' { $last.Current.IsOffscreen }
            $null = [GalleryProbe]::PostMessage($h,0x0100,36,0)
            Wait-Gallery 'Home restoring the list' { !$first.Current.IsOffscreen -and $last.Current.IsOffscreen }
        }
    }
    if ($AllSamples) {
        $commands = 24..27 | ForEach-Object { "Open($_)" }
        foreach ($id in $commands + @($links | Where-Object { $_ -notin $commands })) {
            $name = (Get-ItemById $id).Current.Name
            (Get-ActionPattern $id 'Invoke').Invoke()
            Assert-CommandSample $name
            (Get-ActionPattern 'Demo(Source)' 'ExpandCollapse').Expand()
            $listing = (Get-ItemById 'Demo(Code)').Current.Name
            if ($listing -notmatch '^use mica_core::prelude::\*;\s+use mica_fluent::prelude::\*;\s+fn example\(') {
                throw "Missing imports or example function for $name"
            }
            # WM_APPCOMMAND with APPCOMMAND_BROWSER_BACKWARD from a mouse.
            $null = [GalleryProbe]::PostMessage($h,0x0319,$h,0x80010000)
            Wait-Selected 'Page(All)'
        }
        "Checked $($links.Count) control pages, code samples and Back commands"
    }
    (Get-ActionPattern 'Open(23)' 'Invoke').Invoke()
    $demoQuery = Get-ActionPattern 'Demo(Query)' 'Value'
    $demoQuery.SetValue('test')
    Wait-Gallery 'independent search editors' { $demoQuery.Current.Value -eq 'test' -and $query.Current.Value -eq '' }
    Open-Page 'Basics'
    if ((Get-ItemById 'Disabled').Current.IsEnabled) {throw 'Disabled action enabled'}
    if ((Get-ItemById 'Add').Current.HelpText -ne 'Increase the click count') {throw 'Tooltip not exposed as UIA HelpText'}
    $old = Get-ActionPattern 'Slider' 'RangeValue'
    $number = Get-ActionPattern 'Number' 'Value'
    $old.SetValue(73)
    Wait-Gallery 'number synced to slider' { $number.Current.Value -eq '73' }
    $number.SetValue('37')
    Wait-Gallery 'slider synced to number' { $old.Current.Value -eq 37 }
    Set-GalleryFocus 'Slider'
    $null = [GalleryProbe]::PostMessage($h,0x0100,39,0)
    Wait-Gallery 'slider keyboard adjustment' { $old.Current.Value -eq 38 }
    if ($TestDesktop) { Assert-IsolatedDrag }
    $language = Get-ItemById 'Language'
    $combo = Get-ActionPattern 'Language' 'ExpandCollapse'
    $combo.Expand()
    Wait-Selected 'Sample(0)'
    # A flyout must keep typed characters and Back from reaching the page.
    $null = [GalleryProbe]::PostMessage($h,0x0102,120,0)
    $null = [GalleryProbe]::PostMessage($h,0x0319,$h,0x80010000)
    $null = [GalleryProbe]::PostMessage($h,0x0100,40,0)
    $null = [GalleryProbe]::PostMessage($h,0x0100,27,0)
    Wait-Gallery 'Escape closing the combo without changing its selection' {
        $combo.Current.ExpandCollapseState -eq 'Collapsed' -and $language.Current.Name -match 'Multilingual'
    }
    Wait-Selected 'Page(Basics)'
    if ($query.Current.Value -ne '') { throw 'Flyout leaked text to search' }
    $combo.Expand()
    (Get-ActionPattern 'Sample(1)' 'SelectionItem').Select()
    Wait-Gallery 'English selected and combo closed' {
        $combo.Current.ExpandCollapseState -eq 'Collapsed' -and $language.Current.Name -match 'English'
    }
    Open-Page 'Settings'
    $test = $false
    try { $old.SetValue(42) } catch { $test = $true }
    if (!$test) {throw 'Stale UIA element still active'}
    $panel = Get-ActionPattern 'Advanced' 'ExpandCollapse'
    $panel.Collapse()
    $panel.Collapse()
    Wait-Gallery 'collapsed settings' { $panel.Current.ExpandCollapseState -eq 'Collapsed' }
    $panel.Expand()
    Wait-Gallery 'expanded settings' { $panel.Current.ExpandCollapseState -eq 'Expanded' }
    (Get-ActionPattern 'Theme(2)' 'SelectionItem').Select()
    Wait-Selected 'Theme(2)'
    Set-GalleryFocus 'Theme(2)'
    $null = [GalleryProbe]::PostMessage($h,0x0100,37,0)
    Wait-Selected 'Theme(1)'
    Open-Page 'Picker'
    (Get-ActionPattern 'Mode(true)' 'SelectionItem').Select()
    Wait-Selected 'Mode(true)'
    $hue = Get-ActionPattern 'Channel(Hue)' 'RangeValue'
    $hue.SetValue(42)
    Wait-Gallery 'hue 42' { $hue.Current.Value -eq 42 }
    if ($TestDesktop) { Assert-ColorDialog }
    Open-Page 'More'
    $all = Get-ActionPattern 'Extra(All)' 'Toggle'
    if ($all.Current.ToggleState -ne 'Indeterminate') {throw 'Missing mixed state'}
    $all.Toggle()
    Wait-Gallery 'checked master checkbox' { $all.Current.ToggleState -eq 'On' }
    $bar = Get-ActionPattern 'Extra(Bar)' 'RangeValue'
    if (!$bar.Current.IsReadOnly -or $bar.Current.Value -ne 60) {throw 'Incorrect progress range'}
    (Get-ActionPattern 'Extra(Next)' 'Invoke').Invoke()
    Wait-Gallery 'progress 70' { $bar.Current.Value -eq 70 }
    (Get-ActionPattern 'Extra(Tab(1))' 'SelectionItem').Select()
    Wait-Selected 'Extra(Tab(1))'
    Assert-SelectionGroup 'Extra(Tab(1))' 'Tab'
    Assert-FolderTree
    (Get-ActionPattern 'Extra(OpenList)' 'Invoke').Invoke()
    $listLink = Get-ItemById 'Extra(OpenList)'
    Wait-Gallery 'open virtual list' { $listLink.Current.Name -eq 'Hide virtual list' }
    Set-GalleryFocus 'Extra(OpenList)'
    $null = [GalleryProbe]::PostMessage($h,0x0100,35,0)
    $row = Get-ItemById 'Extra(Row(999))'
    Wait-Gallery 'visible last virtual row' { !$row.Current.IsOffscreen }
    (Get-ActionPattern 'Extra(Row(999))' 'SelectionItem').Select()
    Wait-Selected 'Extra(Row(999))'
    Assert-SelectionGroup 'Extra(Row(999))' 'List' 'Extra(Row(0))'
    Set-GalleryFocus 'Extra(Row(999))'
    $null = [GalleryProbe]::PostMessage($h,0x0100,36,0)
    Wait-Selected 'Extra(Row(0))'
    Assert-SelectionGroup 'Extra(Row(0))' 'List' 'Extra(Row(999))'
    (Get-ActionPattern 'Extra(OpenGrid)' 'Invoke').Invoke()
    $gridLink = Get-ItemById 'Extra(OpenGrid)'
    Wait-Gallery 'open virtual grid' { $gridLink.Current.Name -eq 'Hide grid' }
    Set-GalleryFocus 'Extra(OpenGrid)'
    $null = [GalleryProbe]::PostMessage($h,0x0100,35,0)
    $tile = Get-ItemById 'Extra(Tile(999))'
    Wait-Gallery 'visible last grid tile' { !$tile.Current.IsOffscreen }
    Set-GalleryFocus 'Extra(Tile(999))'
    $null = [GalleryProbe]::PostMessage($h,0x0100,36,0)
    Wait-Selected 'Extra(Tile(0))'
    'Gallery UI Automation checks passed'
 } finally {
    if (!$process.HasExited) {
        if ($TestDesktop) {
            $modal = [GalleryProbe]::FindWindow('#32770', 'Edit color')
            [uint32]$modalOwner = 0
            if ($modal -ne 0 -and [GalleryProbe]::GetWindowThreadProcessId($modal, [ref]$modalOwner) -and $modalOwner -eq $process.Id) {
                $null = [GalleryProbe]::PostMessage($modal,0x0010,0,0)
            }
        }
        $null = $process.CloseMainWindow()
        if (!$process.WaitForExit(3000)) {
            $process.Kill()
            if (!$process.WaitForExit(3000)) { throw 'Gallery did not exit after termination' }
        }
    }
    if (!$TestDesktop) {
        $dataDir = Join-Path $profileDir 'FluentUiGallery'
        Remove-Item -LiteralPath (Join-Path $dataDir 'library.txt') -ErrorAction SilentlyContinue
        foreach ($dir in $dataDir, $profileDir) {
            if ([IO.Directory]::Exists($dir) -and ![IO.Directory]::GetFileSystemEntries($dir).Length) {
                [IO.Directory]::Delete($dir)
            }
        }
    }
    $exitCode = $process.ExitCode
    $process.Dispose()
    if ($exitCode -ne 0) {throw "Gallery exit $exitCode"}
}

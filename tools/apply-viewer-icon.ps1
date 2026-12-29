# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 羽梦千景 Raku Inkyetta
#
# 将字体查看器图标（32512）、8 个字体格式图标（32520..32527）以及
# .otc / .woff / .woff2 / .fon / .fnt 的多语言文件类型描述字符串表（101..105）写入
# `fontfox-viewer.exe`，并将自动更新模块图标（32512）写入 `fontfox-elevator.exe` 的 Win32 资源，
# 保留各自原有版本信息与 app.manifest。

param(
    [ValidateSet('debug', 'release')]
    [string]$Profile = 'debug'
)

$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$exePath = Join-Path $projectRoot "src-tauri\target\$Profile\fontfox-viewer.exe"
$elevatorExePath = Join-Path $projectRoot "src-tauri\target\$Profile\fontfox-elevator.exe"
$iconsDir = Join-Path $projectRoot 'src-tauri\icons'
$formatsDir = Join-Path $iconsDir 'formats'
$elevatorIconPath = Join-Path $iconsDir 'elevator.ico'

if (-not (Test-Path -LiteralPath $exePath)) {
    throw "Viewer executable not found: $exePath"
}
if (-not (Test-Path -LiteralPath $elevatorIconPath)) {
    throw "Elevator icon file not found: $elevatorIconPath"
}

$iconSpecs = @(
    @{ Id = [uint16]32512; Path = (Join-Path $iconsDir 'viewer.ico') }
    @{ Id = [uint16]32520; Path = (Join-Path $formatsDir 'ttf.ico') }
    @{ Id = [uint16]32521; Path = (Join-Path $formatsDir 'otf.ico') }
    @{ Id = [uint16]32522; Path = (Join-Path $formatsDir 'ttc.ico') }
    @{ Id = [uint16]32523; Path = (Join-Path $formatsDir 'otc.ico') }
    @{ Id = [uint16]32524; Path = (Join-Path $formatsDir 'woff.ico') }
    @{ Id = [uint16]32525; Path = (Join-Path $formatsDir 'woff2.ico') }
    @{ Id = [uint16]32526; Path = (Join-Path $formatsDir 'fon.ico') }
    @{ Id = [uint16]32527; Path = (Join-Path $formatsDir 'fnt.ico') }
)

foreach ($spec in $iconSpecs) {
    if (-not (Test-Path -LiteralPath $spec.Path)) {
        throw "Icon file not found: $($spec.Path)"
    }
}

# 多语言 RT_STRING（字符串 ID 101=.otc / 102=.woff / 103=.woff2 / 104=.fon / 105=.fnt，位于 block 7）
$stringTable = @(
    @{ Lcid = [uint16]0x0409; Otc = 'OpenType Collection Font file'; Woff = 'WOFF Web Font file'; Woff2 = 'WOFF2 Web Font file'; Bitmap = 'System Raster Font file'; Bmfont = 'BMFont Bitmap Font file' }
    @{ Lcid = [uint16]0x0804; Otc = 'OpenType 集合字体文件'; Woff = 'WOFF 网页字体文件'; Woff2 = 'WOFF2 网页字体文件'; Bitmap = '系统点阵字体文件'; Bmfont = 'BMFont 位图字体文件' }
    @{ Lcid = [uint16]0x0404; Otc = 'OpenType 集合字型檔案'; Woff = 'WOFF 網頁字型檔案'; Woff2 = 'WOFF2 網頁字型檔案'; Bitmap = '系統點陣字型檔案'; Bmfont = 'BMFont 點陣字型檔案' }
    @{ Lcid = [uint16]0x0C04; Otc = 'OpenType 集合字體檔案'; Woff = 'WOFF 網頁字體檔案'; Woff2 = 'WOFF2 網頁字體檔案'; Bitmap = '系統點陣字體檔案'; Bmfont = 'BMFont 位圖字體檔案' }
    @{ Lcid = [uint16]0x1404; Otc = 'OpenType 集合字體檔案'; Woff = 'WOFF 網頁字體檔案'; Woff2 = 'WOFF2 網頁字體檔案'; Bitmap = '系統點陣字體檔案'; Bmfont = 'BMFont 位圖字體檔案' }
    @{ Lcid = [uint16]0x0411; Otc = 'OpenType コレクション フォント ファイル'; Woff = 'WOFF Web フォント ファイル'; Woff2 = 'WOFF2 Web フォント ファイル'; Bitmap = 'システム ビットマップ フォント ファイル'; Bmfont = 'BMFont ビットマップ フォント ファイル' }
    @{ Lcid = [uint16]0x0412; Otc = 'OpenType 컬렉션 글꼴 파일'; Woff = 'WOFF 웹 글꼴 파일'; Woff2 = 'WOFF2 웹 글꼴 파일'; Bitmap = '시스템 래스터 글꼴 파일'; Bmfont = 'BMFont 비트맵 글꼴 파일' }
    @{ Lcid = [uint16]0x040C; Otc = 'Fichier de collection de polices OpenType'; Woff = 'Fichier de police Web WOFF'; Woff2 = 'Fichier de police Web WOFF2'; Bitmap = 'Fichier de police bitmap système'; Bmfont = 'Fichier de police bitmap BMFont' }
    @{ Lcid = [uint16]0x0419; Otc = 'Файл коллекции шрифтов OpenType'; Woff = 'Файл веб-шрифта WOFF'; Woff2 = 'Файл веб-шрифта WOFF2'; Bitmap = 'Файл системного растрового шрифта'; Bmfont = 'Файл растрового шрифта BMFont' }
)

$helperType = @'
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class PeViewerResourceUpdater
{
    private const uint LOAD_LIBRARY_AS_DATAFILE = 0x00000002;
    private static readonly IntPtr RT_ICON = (IntPtr)3;
    private static readonly IntPtr RT_STRING = (IntPtr)6;
    private static readonly IntPtr RT_GROUP_ICON = (IntPtr)14;

    private static bool IsTransientLockError(int code)
    {
        // ERROR_ACCESS_DENIED (5), ERROR_SHARING_VIOLATION (32),
        // ERROR_LOCK_VIOLATION (33), ERROR_OPEN_FAILED (110)
        return code == 5 || code == 32 || code == 33 || code == 110;
    }

    private static Win32Exception MakeWin32Error(string op, int code)
    {
        return new Win32Exception(
            code,
            op + " (Win32 error " + code + ": " + new Win32Exception(code).Message + ")"
        );
    }

    private static void CommitWithRetry(Action attempt)
    {
        const int maxAttempts = 6;
        for (int i = 0; i < maxAttempts; i++)
        {
            try
            {
                attempt();
                return;
            }
            catch (Win32Exception ex)
            {
                if (!IsTransientLockError(ex.NativeErrorCode) || i + 1 >= maxAttempts)
                {
                    throw;
                }
                Thread.Sleep(150 * (i + 1));
            }
        }
    }

    private delegate bool EnumResNameProc(IntPtr hModule, IntPtr lpszType, IntPtr lpszName, IntPtr lParam);
    private delegate bool EnumResLangProc(IntPtr hModule, IntPtr lpszType, IntPtr lpszName, ushort wIDLanguage, IntPtr lParam);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr LoadLibraryExW(string lpFileName, IntPtr hFile, uint dwFlags);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool FreeLibrary(IntPtr hModule);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern bool EnumResourceNamesW(IntPtr hModule, IntPtr lpType, EnumResNameProc lpEnumFunc, IntPtr lParam);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern bool EnumResourceLanguagesW(IntPtr hModule, IntPtr lpType, IntPtr lpName, EnumResLangProc lpEnumFunc, IntPtr lParam);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr BeginUpdateResourceW(string pFileName, bool bDeleteExistingResources);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern bool UpdateResourceW(IntPtr hUpdate, IntPtr lpType, IntPtr lpName, ushort wLanguage, byte[] lpData, uint cbData);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool EndUpdateResourceW(IntPtr hUpdate, bool fDiscard);

    private static List<Tuple<IntPtr, IntPtr, ushort>> CollectExisting(string exePath, IntPtr[] types)
    {
        var existing = new List<Tuple<IntPtr, IntPtr, ushort>>();
        IntPtr hMod = LoadLibraryExW(exePath, IntPtr.Zero, LOAD_LIBRARY_AS_DATAFILE);
        if (hMod == IntPtr.Zero)
        {
            throw MakeWin32Error("LoadLibraryExW failed", Marshal.GetLastWin32Error());
        }
        try
        {
            foreach (IntPtr resType in types)
            {
                EnumResNameProc nameProc = (mod, type, name, lParam) =>
                {
                    if ((long)name > 0xFFFF) return true;
                    EnumResLangProc langProc = (m, t, n, lang, lp) =>
                    {
                        existing.Add(Tuple.Create(t, n, lang));
                        return true;
                    };
                    EnumResourceLanguagesW(mod, type, name, langProc, IntPtr.Zero);
                    return true;
                };
                EnumResourceNamesW(hMod, resType, nameProc, IntPtr.Zero);
            }
        }
        finally
        {
            FreeLibrary(hMod);
        }
        return existing;
    }

    private static byte[] BuildStringBlock(Dictionary<int, string> slotStrings)
    {
        using (var ms = new MemoryStream())
        using (var bw = new BinaryWriter(ms, Encoding.Unicode))
        {
            for (int slot = 0; slot < 16; slot++)
            {
                string val;
                if (slotStrings.TryGetValue(slot, out val) && !string.IsNullOrEmpty(val))
                {
                    byte[] utf16 = Encoding.Unicode.GetBytes(val);
                    bw.Write((ushort)(utf16.Length / 2));
                    bw.Write(utf16);
                }
                else
                {
                    bw.Write((ushort)0);
                }
            }
            return ms.ToArray();
        }
    }

    public static int UpdateResources(
        string exePath,
        ushort[] groupIds,
        string[] icoPaths,
        ushort[] stringLcids,
        string[] otcNames,
        string[] woffNames,
        string[] woff2Names,
        string[] bitmapNames,
        string[] bmfontNames)
    {
        if (groupIds.Length != icoPaths.Length)
        {
            throw new ArgumentException("groupIds and icoPaths length mismatch.");
        }
        if (stringLcids.Length != otcNames.Length
            || stringLcids.Length != woffNames.Length
            || stringLcids.Length != woff2Names.Length
            || stringLcids.Length != bitmapNames.Length
            || stringLcids.Length != bmfontNames.Length)
        {
            throw new ArgumentException("string table array length mismatch.");
        }

        var iconEntries = new List<Tuple<ushort, byte[]>>();
        var groupEntries = new List<Tuple<ushort, byte[]>>();
        ushort nextIconId = 1;

        for (int g = 0; g < groupIds.Length; g++)
        {
            byte[] ico = File.ReadAllBytes(icoPaths[g]);
            if (ico.Length < 6) throw new InvalidDataException("Invalid ICO header: " + icoPaths[g]);

            ushort reserved = BitConverter.ToUInt16(ico, 0);
            ushort type = BitConverter.ToUInt16(ico, 2);
            ushort count = BitConverter.ToUInt16(ico, 4);
            if (reserved != 0 || type != 1 || count == 0 || ico.Length < 6 + count * 16)
            {
                throw new InvalidDataException("Invalid ICO directory: " + icoPaths[g]);
            }

            byte[] groupData = new byte[6 + count * 14];
            Buffer.BlockCopy(ico, 0, groupData, 0, 6);

            for (int i = 0; i < count; i++)
            {
                int srcOff = 6 + i * 16;
                int dstOff = 6 + i * 14;
                uint size = BitConverter.ToUInt32(ico, srcOff + 8);
                uint offset = BitConverter.ToUInt32(ico, srcOff + 12);
                if ((long)offset + size > ico.Length)
                {
                    throw new InvalidDataException("ICO frame out of bounds: " + icoPaths[g]);
                }
                byte[] frame = new byte[size];
                Buffer.BlockCopy(ico, (int)offset, frame, 0, (int)size);

                ushort iconId = nextIconId++;
                iconEntries.Add(Tuple.Create(iconId, frame));

                Buffer.BlockCopy(ico, srcOff, groupData, dstOff, 12);
                groupData[dstOff + 12] = (byte)(iconId & 0xFF);
                groupData[dstOff + 13] = (byte)((iconId >> 8) & 0xFF);
            }

            groupEntries.Add(Tuple.Create(groupIds[g], groupData));
        }

        // 字符串 ID 101..105 均落在 block 7（(101 >> 4) + 1 = 7，槽位 5 / 6 / 7 / 8 / 9）
        IntPtr stringBlockId = (IntPtr)7;
        var stringEntries = new List<Tuple<ushort, byte[]>>();
        for (int i = 0; i < stringLcids.Length; i++)
        {
            var slots = new Dictionary<int, string>
            {
                { 101 & 0xF, otcNames[i] },
                { 102 & 0xF, woffNames[i] },
                { 103 & 0xF, woff2Names[i] },
                { 104 & 0xF, bitmapNames[i] },
                { 105 & 0xF, bmfontNames[i] },
            };
            stringEntries.Add(Tuple.Create(stringLcids[i], BuildStringBlock(slots)));
        }

        CommitWithRetry(() =>
        {
            var existing = CollectExisting(exePath, new[] { RT_GROUP_ICON, RT_ICON, RT_STRING });
            IntPtr hUpdate = BeginUpdateResourceW(exePath, false);
            if (hUpdate == IntPtr.Zero)
            {
                throw MakeWin32Error("BeginUpdateResourceW failed", Marshal.GetLastWin32Error());
            }

            bool committed = false;
            try
            {
                foreach (var item in existing)
                {
                    if (!UpdateResourceW(hUpdate, item.Item1, item.Item2, item.Item3, null, 0))
                    {
                        throw MakeWin32Error("Failed to clear existing resource", Marshal.GetLastWin32Error());
                    }
                }
                foreach (var entry in iconEntries)
                {
                    if (!UpdateResourceW(hUpdate, RT_ICON, (IntPtr)entry.Item1, 0, entry.Item2, (uint)entry.Item2.Length))
                    {
                        throw MakeWin32Error("Failed to write RT_ICON", Marshal.GetLastWin32Error());
                    }
                }
                foreach (var entry in groupEntries)
                {
                    if (!UpdateResourceW(hUpdate, RT_GROUP_ICON, (IntPtr)entry.Item1, 0, entry.Item2, (uint)entry.Item2.Length))
                    {
                        throw MakeWin32Error("Failed to write RT_GROUP_ICON", Marshal.GetLastWin32Error());
                    }
                }
                foreach (var entry in stringEntries)
                {
                    if (!UpdateResourceW(hUpdate, RT_STRING, stringBlockId, entry.Item1, entry.Item2, (uint)entry.Item2.Length))
                    {
                        throw MakeWin32Error("Failed to write RT_STRING", Marshal.GetLastWin32Error());
                    }
                }
                if (!EndUpdateResourceW(hUpdate, false))
                {
                    throw MakeWin32Error("EndUpdateResourceW failed", Marshal.GetLastWin32Error());
                }
                committed = true;
            }
            finally
            {
                if (!committed)
                {
                    EndUpdateResourceW(hUpdate, true);
                }
            }
        });
        return iconEntries.Count;
    }

    public static int UpdateIconsOnly(string exePath, ushort[] groupIds, string[] icoPaths)
    {
        if (groupIds.Length != icoPaths.Length)
        {
            throw new ArgumentException("groupIds and icoPaths length mismatch.");
        }

        var iconEntries = new List<Tuple<ushort, byte[]>>();
        var groupEntries = new List<Tuple<ushort, byte[]>>();
        ushort nextIconId = 1;

        for (int g = 0; g < groupIds.Length; g++)
        {
            byte[] ico = File.ReadAllBytes(icoPaths[g]);
            if (ico.Length < 6) throw new InvalidDataException("Invalid ICO header: " + icoPaths[g]);

            ushort reserved = BitConverter.ToUInt16(ico, 0);
            ushort type = BitConverter.ToUInt16(ico, 2);
            ushort count = BitConverter.ToUInt16(ico, 4);
            if (reserved != 0 || type != 1 || count == 0 || ico.Length < 6 + count * 16)
            {
                throw new InvalidDataException("Invalid ICO directory: " + icoPaths[g]);
            }

            byte[] groupData = new byte[6 + count * 14];
            Buffer.BlockCopy(ico, 0, groupData, 0, 6);

            for (int i = 0; i < count; i++)
            {
                int srcOff = 6 + i * 16;
                int dstOff = 6 + i * 14;
                uint size = BitConverter.ToUInt32(ico, srcOff + 8);
                uint offset = BitConverter.ToUInt32(ico, srcOff + 12);
                if ((long)offset + size > ico.Length)
                {
                    throw new InvalidDataException("ICO frame out of bounds: " + icoPaths[g]);
                }
                byte[] frame = new byte[size];
                Buffer.BlockCopy(ico, (int)offset, frame, 0, (int)size);

                ushort iconId = nextIconId++;
                iconEntries.Add(Tuple.Create(iconId, frame));

                Buffer.BlockCopy(ico, srcOff, groupData, dstOff, 12);
                groupData[dstOff + 12] = (byte)(iconId & 0xFF);
                groupData[dstOff + 13] = (byte)((iconId >> 8) & 0xFF);
            }

            groupEntries.Add(Tuple.Create(groupIds[g], groupData));
        }

        CommitWithRetry(() =>
        {
            var existing = CollectExisting(exePath, new[] { RT_GROUP_ICON, RT_ICON });
            IntPtr hUpdate = BeginUpdateResourceW(exePath, false);
            if (hUpdate == IntPtr.Zero)
            {
                throw MakeWin32Error("BeginUpdateResourceW failed", Marshal.GetLastWin32Error());
            }

            bool committed = false;
            try
            {
                foreach (var item in existing)
                {
                    if (!UpdateResourceW(hUpdate, item.Item1, item.Item2, item.Item3, null, 0))
                    {
                        throw MakeWin32Error("Failed to clear existing icon resource", Marshal.GetLastWin32Error());
                    }
                }
                foreach (var entry in iconEntries)
                {
                    if (!UpdateResourceW(hUpdate, RT_ICON, (IntPtr)entry.Item1, 0, entry.Item2, (uint)entry.Item2.Length))
                    {
                        throw MakeWin32Error("Failed to write RT_ICON", Marshal.GetLastWin32Error());
                    }
                }
                foreach (var entry in groupEntries)
                {
                    if (!UpdateResourceW(hUpdate, RT_GROUP_ICON, (IntPtr)entry.Item1, 0, entry.Item2, (uint)entry.Item2.Length))
                    {
                        throw MakeWin32Error("Failed to write RT_GROUP_ICON", Marshal.GetLastWin32Error());
                    }
                }
                if (!EndUpdateResourceW(hUpdate, false))
                {
                    throw MakeWin32Error("EndUpdateResourceW failed", Marshal.GetLastWin32Error());
                }
                committed = true;
            }
            finally
            {
                if (!committed)
                {
                    EndUpdateResourceW(hUpdate, true);
                }
            }
        });
        return iconEntries.Count;
    }
}
'@

if (-not ('PeViewerResourceUpdater' -as [type])) {
    Add-Type -TypeDefinition $helperType -Language CSharp
}

[uint16[]]$ids = $iconSpecs | ForEach-Object { $_.Id }
[string[]]$paths = $iconSpecs | ForEach-Object { $_.Path }
[uint16[]]$lcids = $stringTable | ForEach-Object { $_.Lcid }
[string[]]$otcs = $stringTable | ForEach-Object { $_.Otc }
[string[]]$woffs = $stringTable | ForEach-Object { $_.Woff }
[string[]]$woff2s = $stringTable | ForEach-Object { $_.Woff2 }
[string[]]$bitmaps = $stringTable | ForEach-Object { $_.Bitmap }
[string[]]$bmfonts = $stringTable | ForEach-Object { $_.Bmfont }

$totalFrames = [PeViewerResourceUpdater]::UpdateResources($exePath, $ids, $paths, $lcids, $otcs, $woffs, $woff2s, $bitmaps, $bmfonts)
Write-Host "[icon] 已将 $($iconSpecs.Count) 组图标（共 $totalFrames 帧）与 $($stringTable.Count) 组语言字符串表写入 $Profile/fontfox-viewer.exe" -ForegroundColor DarkGray

if (Test-Path -LiteralPath $elevatorExePath) {
    $elevFrames = [PeViewerResourceUpdater]::UpdateIconsOnly($elevatorExePath, [uint16[]]@(32512), [string[]]@($elevatorIconPath))
    Write-Host "[icon] 已将自动更新图标（共 $elevFrames 帧）写入 $Profile/fontfox-elevator.exe" -ForegroundColor DarkGray
}

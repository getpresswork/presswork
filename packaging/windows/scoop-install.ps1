$classes = if ($global) { 'HKLM:\Software\Classes' } else { 'HKCU:\Software\Classes' }
$program = "$dir\presswork.exe"
$values = @(
    @('Presswork.Typst', '(default)', 'Typst document'),
    @('Presswork.Typst\DefaultIcon', '(default)', "`"$program`",0"),
    @('Presswork.Typst\shell\open\command', '(default)', "`"$program`" `"%1`""),
    @('.typ\OpenWithProgIds', 'Presswork.Typst', 'Presswork'),
    @('Applications\presswork.exe\SupportedTypes', '.typ', 'Presswork'),
    @('presswork', '(default)', 'URL:Presswork link'),
    @('presswork', 'URL Protocol', ''),
    @('presswork\DefaultIcon', '(default)', "`"$program`",0"),
    @('presswork\shell\open\command', '(default)', "`"$program`" `"%1`""),
    @('Directory\shell\Presswork', '(default)', 'Open with Presswork'),
    @('Directory\shell\Presswork', 'Icon', "`"$program`""),
    @('Directory\shell\Presswork\command', '(default)', "`"$program`" `"%V`""),
    @('Directory\Background\shell\Presswork', '(default)', 'Open with Presswork'),
    @('Directory\Background\shell\Presswork', 'Icon', "`"$program`""),
    @('Directory\Background\shell\Presswork\command', '(default)', "`"$program`" `"%V`"")
)
foreach ($value in $values) {
    $key = "$classes\$($value[0])"
    if (-not (Test-Path $key)) { New-Item $key -Force | Out-Null }
    Set-ItemProperty $key -Name $value[1] -Value $value[2]
}

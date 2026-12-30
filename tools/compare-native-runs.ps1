# Join per-map reports by field identity using the packaged Rust comparator.
# Each immediate subfolder is a map key. It may contain at most one report.tsv.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Cli,
    [Parameter(Mandatory)][string]$Reference,
    [Parameter(Mandatory)][string]$Candidate,
    [Parameter(Mandatory)][string]$Destination
)
$ErrorActionPreference = 'Stop'
$exe = (Get-Item -LiteralPath $Cli).FullName
if (Test-Path -LiteralPath $Destination) { throw 'Choose a new comparison directory.' }

function Get-ReportInventory([string]$Directory) {
    $entries = @{}
    foreach ($folder in Get-ChildItem -LiteralPath $Directory -Directory) {
        $reports = @(Get-ChildItem -LiteralPath $folder.FullName -Recurse -File -Filter 'report.tsv')
        if ($reports.Count -gt 1) { throw "Ambiguous report in $($folder.FullName)" }
        $entries[$folder.Name] = if ($reports.Count) { $reports[0].FullName } else { $null }
    }
    if (!$entries.Count) { throw "Empty map set in $Directory" }
    return $entries
}

function Get-FieldSummary([string]$Map, [string]$Before, [string]$After) {
    $row = [ordered]@{
        Map=$Map; Status='Compared'; Before=$null; After=$null
        Resolved=$null; Downgraded=$null; NewPartial=$null; Missing=$null
        Fields=$null; Unsupported=$null; Blocked=$null; Unstable=$null
    }
    if (!$Before -or !$After) {
        # A failed build never contributes zero Partial to either total.
        $row.Status = if (!$Before -and !$After) { 'No reports' }
            elseif (!$Before) { 'No reference' } else { 'No candidate' }
        return [pscustomobject]$row
    }
    $json = & $exe --compare-reports $Before $After
    if ($LASTEXITCODE) { throw "Failed to compare $Map" }
    $result = ConvertFrom-Json -InputObject ($json -join '') -AsHashtable
    $row.Before = [int]$result.reference.counts.Partial
    $row.After = [int]$result.candidate.counts.Partial
    $row.Fields = $result.candidate.fields
    foreach ($key in 'Resolved','Downgraded','Missing') {
        $row[$key] = [int]$result.transitions[$key.ToLowerInvariant()]
    }
    $row.NewPartial = [int]$result.transitions.additionalPartial
    foreach ($key in 'Unsupported','Blocked','Unstable') {
        $row[$key] = [int]$result.candidate.counts[$key]
    }
    $json | Set-Content -LiteralPath (Join-Path $Destination "$Map.json") -Encoding utf8
    return [pscustomobject]$row
}

$old = Get-ReportInventory $Reference
$new = Get-ReportInventory $Candidate
$maps = @($old.Keys) + @($new.Keys) | Sort-Object -Unique
New-Item -ItemType Directory -Path $Destination | Out-Null
$stats = foreach ($map in $maps) {
    Get-FieldSummary $map $old[$map] $new[$map]
}
$stats | Export-Csv -LiteralPath (Join-Path $Destination 'summary.tsv') -Delimiter ([char]9) -NoTypeInformation -Encoding utf8BOM
$stats

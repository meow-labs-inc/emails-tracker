module Mailsuite
  ( ParsedMailsuite
  , parseMailsuiteText
  ) where

import Prelude

import Data.Array as Array
import Data.Array.NonEmpty as NEA
import Data.Foldable (foldl)
import Data.Int as Int
import Data.Maybe (Maybe(..), fromMaybe, isJust)
import Data.Number as Number
import Data.String as String
import Data.String.CodeUnits as SCU
import Data.String.Pattern (Pattern(..))
import Data.String.Regex (Regex, match, replace, test)
import Data.String.Regex.Flags (global, ignoreCase, noFlags)
import Data.String.Regex.Unsafe (unsafeRegex)
import Interop (isoFromUtcMs, parseDateMs, zonedToUtcMs)
import Types (IncomingMailsuiteEvent)

type ParsedMailsuite =
  { subject :: String
  , sentTo :: String
  , detectedTz :: String
  , effectiveTz :: String
  , events :: Array IncomingMailsuiteEvent
  }

data ParsedDateTime
  = WallClock
      { year :: Int
      , month :: Int
      , day :: Int
      , hour :: Int
      , minute :: Int
      , second :: Int
      , hasSeconds :: Boolean
      }
  | DirectUtc
      { utcMs :: Number
      , hasSeconds :: Boolean
      }

reNbsp :: Regex
reNbsp = unsafeRegex "\x00A0" global

rePua :: Regex
rePua = unsafeRegex "[\xE000-\xF8FF]" global

reSpaces :: Regex
reSpaces = unsafeRegex "\\s+" global

reSubject :: Regex
reSubject = unsafeRegex "^Subject[:\\s]+(.+)$" ignoreCase

reTimezone :: Regex
reTimezone = unsafeRegex "^Timezone[:\\s]+([A-Za-z0-9_/+\\-]+)$" ignoreCase

reSentTo :: Regex
reSentTo = unsafeRegex "^Sent\\s+to[:\\s]+(.+)$" ignoreCase

reSentToBare :: Regex
reSentToBare = unsafeRegex "^Sent\\s+to:?$" ignoreCase

reOtherHeaderOrSection :: Regex
reOtherHeaderOrSection = unsafeRegex
  "^(?:From|Message\\s+ID|Sent\\s+on|Tracking\\s+history|Page\\s+\\d+/\\d+|Email\\s+Delivery\\s+Certificate|\\d{4}\\s*©\\s*Mailsuite)(?:[:\\s]|$)"
  ignoreCase

reHistory :: Regex
reHistory = unsafeRegex
  "^(?:[^A-Za-z0-9]{0,5}\\s*)?(Opened|Clicked|Link\\s+clicked|PDF\\s+viewed|Viewed)\\s+on\\s+(.+?)(?:\\s+by\\s+(.+))?$"
  ignoreCase

reDateDayFirst :: Regex
reDateDayFirst = unsafeRegex
  "^(\\d{1,2})\\s+([A-Za-z]+),?\\s+(\\d{4})(?:,?\\s+at|\\s*,?\\s+)\\s*(\\d{1,2}):(\\d{2})(?::(\\d{2}))?\\s*(AM|PM)?$"
  ignoreCase

reDateMonthFirst :: Regex
reDateMonthFirst = unsafeRegex
  "^([A-Za-z]+)\\s+(\\d{1,2}),?\\s+(\\d{4})(?:,?\\s+at|\\s*,?\\s+)\\s*(\\d{1,2}):(\\d{2})(?::(\\d{2}))?\\s*(AM|PM)?$"
  ignoreCase

reIsoPrefix :: Regex
reIsoPrefix = unsafeRegex "^\\d{4}-\\d{2}-\\d{2}[T\\s]\\d{2}:\\d{2}" noFlags

reIsoTz :: Regex
reIsoTz = unsafeRegex "(?:[zZ]|[+-]\\d{2}:?\\d{2})$" noFlags

reHasSeconds :: Regex
reHasSeconds = unsafeRegex ":\\d{2}:\\d{2}" noFlags

reIsoLocal :: Regex
reIsoLocal = unsafeRegex "^(\\d{4})-(\\d{2})-(\\d{2})[T\\s](\\d{2}):(\\d{2})(?::(\\d{2}))?" noFlags

reCsvTime :: Regex
reCsvTime = unsafeRegex "time|date|opened|created|timestamp" ignoreCase

reCsvRecip :: Regex
reCsvRecip = unsafeRegex "recipient|email|contact|to|by" ignoreCase

reCsvSubj :: Regex
reCsvSubj = unsafeRegex "subject|title" ignoreCase

reCsvType :: Regex
reCsvType = unsafeRegex "event|type|action" ignoreCase

monthNumber :: String -> Maybe Int
monthNumber s = case String.toLower s of
  "jan" -> Just 1
  "january" -> Just 1
  "feb" -> Just 2
  "february" -> Just 2
  "mar" -> Just 3
  "march" -> Just 3
  "apr" -> Just 4
  "april" -> Just 4
  "may" -> Just 5
  "jun" -> Just 6
  "june" -> Just 6
  "jul" -> Just 7
  "july" -> Just 7
  "aug" -> Just 8
  "august" -> Just 8
  "sep" -> Just 9
  "sept" -> Just 9
  "september" -> Just 9
  "oct" -> Just 10
  "october" -> Just 10
  "nov" -> Just 11
  "november" -> Just 11
  "dec" -> Just 12
  "december" -> Just 12
  _ -> Nothing

groupAt :: Int -> NEA.NonEmptyArray (Maybe String) -> Maybe String
groupAt idx arr = join (NEA.index arr idx)

applyAmPm :: Int -> Maybe String -> Int
applyAmPm hour ampm = case map String.toUpper ampm of
  Just "PM" | hour < 12 -> hour + 12
  Just "AM" | hour == 12 -> 0
  _ -> hour

parseDateTimeComponents :: String -> Maybe ParsedDateTime
parseDateTimeComponents raw =
  let
    s = String.trim (replace reSpaces " " raw)
  in
    case match reDateDayFirst s of
      Just m -> do
        day <- Int.fromString =<< groupAt 1 m
        month <- monthNumber =<< groupAt 2 m
        year <- Int.fromString =<< groupAt 3 m
        hour0 <- Int.fromString =<< groupAt 4 m
        minute <- Int.fromString =<< groupAt 5 m
        let secOpt = groupAt 6 m
        let second = fromMaybe 0 (secOpt >>= Int.fromString)
        let hour = applyAmPm hour0 (groupAt 7 m)
        pure $ WallClock { year, month, day, hour, minute, second, hasSeconds: isJust secOpt }
      Nothing -> case match reDateMonthFirst s of
        Just m -> do
          month <- monthNumber =<< groupAt 1 m
          day <- Int.fromString =<< groupAt 2 m
          year <- Int.fromString =<< groupAt 3 m
          hour0 <- Int.fromString =<< groupAt 4 m
          minute <- Int.fromString =<< groupAt 5 m
          let secOpt = groupAt 6 m
          let second = fromMaybe 0 (secOpt >>= Int.fromString)
          let hour = applyAmPm hour0 (groupAt 7 m)
          pure $ WallClock { year, month, day, hour, minute, second, hasSeconds: isJust secOpt }
        Nothing ->
          if test reIsoPrefix s then
            if test reIsoTz s then do
              ms <- parseDateMs s
              pure $ DirectUtc { utcMs: ms, hasSeconds: test reHasSeconds s }
            else do
              m <- match reIsoLocal s
              year <- Int.fromString =<< groupAt 1 m
              month <- Int.fromString =<< groupAt 2 m
              day <- Int.fromString =<< groupAt 3 m
              hour <- Int.fromString =<< groupAt 4 m
              minute <- Int.fromString =<< groupAt 5 m
              let secOpt = groupAt 6 m
              let second = fromMaybe 0 (secOpt >>= Int.fromString)
              pure $ WallClock { year, month, day, hour, minute, second, hasSeconds: isJust secOpt }
          else Nothing

resolveUtcMs :: ParsedDateTime -> String -> { utcMs :: Number, hasSeconds :: Boolean }
resolveUtcMs (DirectUtc r) _ = r
resolveUtcMs (WallClock w) tz =
  { utcMs: zonedToUtcMs w.year w.month w.day w.hour w.minute w.second tz
  , hasSeconds: w.hasSeconds
  }

parseCsvLine :: String -> Array String
parseCsvLine line =
  let
    chars = SCU.toCharArray line
    step acc ch =
      if acc.skipNext then
        acc { skipNext = false }
      else if acc.inQuotes then
        if ch == '"' then
          if Array.index chars (acc.idx + 1) == Just '"' then
            acc { cur = acc.cur <> "\"", skipNext = true, idx = acc.idx + 1 }
          else
            acc { inQuotes = false, idx = acc.idx + 1 }
        else
          acc { cur = acc.cur <> SCU.singleton ch, idx = acc.idx + 1 }
      else if ch == '"' then
        acc { inQuotes = true, idx = acc.idx + 1 }
      else if ch == ',' then
        acc { out = Array.snoc acc.out (String.trim acc.cur), cur = "", idx = acc.idx + 1 }
      else
        acc { cur = acc.cur <> SCU.singleton ch, idx = acc.idx + 1 }

    finalState = foldl step { out: [], cur: "", inQuotes: false, skipNext: false, idx: 0 } chars
  in
    Array.snoc finalState.out (String.trim finalState.cur)

nonEmpty :: String -> Maybe String
nonEmpty s =
  let trimmed = String.trim s
  in if trimmed == "" then Nothing else Just trimmed

parseMailsuiteText :: String -> Maybe String -> ParsedMailsuite
parseMailsuiteText rawText overrideTz =
  let
    normalized =
      rawText
        # replace reNbsp " "
        # String.replaceAll (Pattern "\r\n") (String.Replacement "\n")
        # String.replaceAll (Pattern "\r") (String.Replacement "\n")

    lines =
      String.split (Pattern "\n") normalized
        # map (\l -> String.trim (replace reSpaces " " (replace rePua "" l)))
        # Array.filter (_ /= "")

    joinNonEmpty parts =
      String.joinWith " " (Array.filter (_ /= "") (map String.trim parts))

    extractHeaders acc line =
      case match reSubject line >>= groupAt 1 # map String.trim of
        Just s | acc.subject == "" ->
          acc { subject = s, activeField = Just "subject", preSentTo = [] }
        _ -> case match reTimezone line >>= groupAt 1 # map String.trim of
          Just tz | acc.detectedTz == "" ->
            acc { detectedTz = tz, activeField = Nothing, preSentTo = [] }
          _ -> case match reSentTo line >>= groupAt 1 # map String.trim of
            Just to | acc.sentTo == "" ->
              acc
                { sentTo = joinNonEmpty (Array.snoc acc.preSentTo to)
                , activeField = Just "sentTo"
                , preSentTo = []
                }
            _ ->
              if test reSentToBare line && acc.sentTo == "" then
                acc
                  { sentTo = joinNonEmpty acc.preSentTo
                  , activeField = Just "sentTo"
                  , preSentTo = []
                  }
              else if test reOtherHeaderOrSection line || test reHistory line then
                acc { activeField = Nothing, preSentTo = [] }
              else case acc.activeField of
                Just "sentTo" ->
                  acc { sentTo = joinNonEmpty [ acc.sentTo, line ] }
                Just "subject" ->
                  acc { subject = joinNonEmpty [ acc.subject, line ] }
                _ ->
                  -- PDF.js vertically-centered table cells can emit the first line of
                  -- "Sent to" recipients right before the bare "Sent to" label.
                  if acc.sentTo == "" && String.contains (Pattern "@") line then
                    acc { preSentTo = Array.snoc acc.preSentTo line }
                  else
                    acc

    headers = foldl extractHeaders { subject: "", detectedTz: "", sentTo: "", activeField: Nothing, preSentTo: [] } lines

    effectiveTz = case overrideTz >>= nonEmpty of
      Just t -> t
      Nothing -> fromMaybe "UTC" (nonEmpty headers.detectedTz)

    parseHistoryLine line = do
      m <- match reHistory line
      actionRaw <- map String.toLower (groupAt 1 m)
      dateStr <- map String.trim (groupAt 2 m)
      dt <- parseDateTimeComponents dateStr
      let resolved = resolveUtcMs dt effectiveTz
      let eventType = if String.contains (Pattern "click") actionRaw then "click" else "open"
      let recipient = case groupAt 3 m >>= nonEmpty of
            Just r -> Just r
            Nothing -> nonEmpty headers.sentTo
      pure
        { ts: Number.floor (resolved.utcMs / 1000.0)
        , timeUtc: isoFromUtcMs resolved.utcMs
        , recipient
        , subject: nonEmpty headers.subject
        , eventType: Just eventType
        , hasSeconds: resolved.hasSeconds
        }

    historyEvents = Array.mapMaybe parseHistoryLine lines

    csvEvents =
      if Array.length historyEvents > 0 then historyEvents
      else case Array.uncons lines of
        Just { head: headerLine, tail: dataLines }
          | String.contains (Pattern ",") headerLine ->
              let
                cols = map String.toLower (parseCsvLine headerLine)
                iTime = Array.findIndex (test reCsvTime) cols
                iRecip = Array.findIndex (test reCsvRecip) cols
                iSubj = Array.findIndex (test reCsvSubj) cols
                iType = Array.findIndex (test reCsvType) cols
                parseRow rowLine = do
                  tIdx <- iTime
                  let row = parseCsvLine rowLine
                  timeVal <- Array.index row tIdx >>= nonEmpty
                  resolved <- case parseDateTimeComponents timeVal of
                    Just dt -> Just (resolveUtcMs dt effectiveTz)
                    Nothing -> map (\ms -> { utcMs: ms, hasSeconds: true }) (parseDateMs timeVal)
                  let rawType = fromMaybe "open" (iType >>= Array.index row >>= nonEmpty)
                  let eventType = if String.contains (Pattern "click") (String.toLower rawType) then "click" else "open"
                  let recipient = iRecip >>= Array.index row >>= nonEmpty
                  let subj = case iSubj >>= Array.index row >>= nonEmpty of
                        Just s -> Just s
                        Nothing -> nonEmpty headers.subject
                  pure
                    { ts: Number.floor (resolved.utcMs / 1000.0)
                    , timeUtc: isoFromUtcMs resolved.utcMs
                    , recipient
                    , subject: subj
                    , eventType: Just eventType
                    , hasSeconds: resolved.hasSeconds
                    }
              in
                Array.mapMaybe parseRow dataLines
        _ -> []
  in
    { subject: headers.subject
    , sentTo: headers.sentTo
    , detectedTz: headers.detectedTz
    , effectiveTz
    , events: csvEvents
    }

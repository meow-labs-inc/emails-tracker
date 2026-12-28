module App (component) where

import Prelude

import Api as Api
import Data.Array as Array
import Data.Either (Either(..))
import Data.Foldable (foldl)
import Data.Int as Int
import Data.Map as Map
import Data.Maybe (Maybe(..), fromMaybe)
import Data.Number as Number
import Data.Set as Set
import Data.String as String
import Data.String.Pattern (Pattern(..))
import Data.Tuple (Tuple(..))
import Effect.Aff (Milliseconds(..), delay)
import Effect.Aff.Class (class MonadAff, liftAff)
import Halogen as H
import Halogen.HTML as HH
import Halogen.HTML.Events as HE
import Halogen.HTML.Properties as HP
import Interop
  ( clickElementById
  , confirmDialog
  , extractFileText
  , formatLocalTime
  , getDraggedFiles
  , getInputFiles
  , resetInputValueById
  )
import Mailsuite (parseMailsuiteText)
import Types
  ( BehaviorMap
  , ClientBehavior
  , EventRow
  , EventWithMatch
  , IncomingMailsuiteEvent
  , MailsuiteEventRow
  , MatchResponse
  , MatchedItem
  , PixelRow
  , PixelSummary
  , ProviderTag
  , RecipientBehavior
  )
import Web.Event.Event (Event, EventType(..), preventDefault, stopPropagation)
import Web.File.File as File
import Web.UIEvent.MouseEvent as MouseEvent

data Tab = PixelsTab | MailsuiteTab

derive instance Eq Tab

data ToastKind = ToastInfo | ToastSuccess | ToastError

type Toast =
  { id :: Int
  , message :: String
  , kind :: ToastKind
  }

type State =
  { tab :: Tab
  , tgEnabled :: Boolean
  , pixels :: Array PixelSummary
  , pixelsLoaded :: Boolean
  , pixelSearch :: String
  , selectedPixelId :: Maybe String
  , selectedPixelMeta :: Maybe PixelRow
  , editLabel :: String
  , editRecipient :: String
  , editNotifyTg :: Boolean
  , events :: Array EventWithMatch
  , eventsTotal :: Int
  , expandedUaIds :: Set.Set Int
  , behaviors :: BehaviorMap
  , rebuildingBehaviors :: Boolean
  -- Mailsuite tab
  , msPixelId :: String
  , msWindowStr :: String
  , msRawText :: String
  , msTimezone :: String
  , msSubject :: String
  , msSentTo :: String
  , msUpdateMeta :: Boolean
  , msSaveUnmatched :: Boolean
  , msFileStatus :: String
  , msDragOver :: Boolean
  , msParsedEvents :: Array IncomingMailsuiteEvent
  , msMatching :: Boolean
  , msResult :: Maybe MatchResponse
  , savedMsFilterPixel :: String
  , savedMsEvents :: Array MailsuiteEventRow
  , savedMsLoaded :: Boolean
  -- Toast
  , toast :: Maybe Toast
  , nextToastId :: Int
  }

data Action
  = Initialize
  | RefreshAll
  | SwitchTab Tab
  | ToggleGlobalTg Boolean
  | SetPixelSearch String
  | SelectPixel String Boolean
  | TogglePixelTg String Boolean
  | StopClick Event
  | JumpToMailsuite String
  | SetEditLabel String
  | SetEditRecipient String
  | SetEditNotifyTg Boolean
  | SavePixelMeta
  | ClearPixelMailsuite
  | ToggleExpandUa Int
  -- Mailsuite actions
  | SetMsPixelId String
  | SetMsWindow String
  | TriggerFileInput
  | HandleFileInput Event
  | HandleDragOver Event
  | HandleDragLeave Event
  | HandleDrop Event
  | SetMsRawText String
  | SetMsTimezone String
  | SetMsSubject String
  | SetMsSentTo String
  | SetMsUpdateMeta Boolean
  | SetMsSaveUnmatched Boolean
  | RunMatch Boolean
  | ClearMsForm
  | SetSavedMsFilter String
  | LoadSavedMailsuite
  | DeleteMailsuiteEvent Int
  | RebuildBehaviors

defaultFileStatus :: String
defaultFileStatus =
  "Supports Mailsuite PDF certificates (parsed client-side in your browser), CSV, and plain text"

initialState :: State
initialState =
  { tab: PixelsTab
  , tgEnabled: true
  , pixels: []
  , pixelsLoaded: false
  , pixelSearch: ""
  , selectedPixelId: Nothing
  , selectedPixelMeta: Nothing
  , editLabel: ""
  , editRecipient: ""
  , editNotifyTg: true
  , events: []
  , eventsTotal: 0
  , expandedUaIds: Set.empty
  , behaviors: Map.empty
  , rebuildingBehaviors: false
  , msPixelId: ""
  , msWindowStr: "120"
  , msRawText: ""
  , msTimezone: ""
  , msSubject: ""
  , msSentTo: ""
  , msUpdateMeta: true
  , msSaveUnmatched: true
  , msFileStatus: defaultFileStatus
  , msDragOver: false
  , msParsedEvents: []
  , msMatching: false
  , msResult: Nothing
  , savedMsFilterPixel: ""
  , savedMsEvents: []
  , savedMsLoaded: false
  , toast: Nothing
  , nextToastId: 1
  }

component :: forall q i o m. MonadAff m => H.Component q i o m
component =
  H.mkComponent
    { initialState: const initialState
    , render
    , eval: H.mkEval H.defaultEval
        { handleAction = handleAction
        , initialize = Just Initialize
        }
    }

-- ============================================================================
-- Helpers
-- ============================================================================

pushToast :: forall o m. MonadAff m => ToastKind -> String -> H.HalogenM State Action () o m Unit
pushToast kind message = do
  st <- H.get
  let tid = st.nextToastId
  H.modify_ _ { toast = Just { id: tid, message, kind }, nextToastId = tid + 1 }
  void $ H.fork do
    liftAff $ delay (Milliseconds 3600.0)
    H.modify_ \s -> case s.toast of
      Just t | t.id == tid -> s { toast = Nothing }
      _ -> s

nonEmpty :: String -> Maybe String
nonEmpty s =
  let trimmed = String.trim s
  in if trimmed == "" then Nothing else Just trimmed

fmtDelta :: Maybe Number -> String
fmtDelta Nothing = "—"
fmtDelta (Just sec) =
  let
    n = Int.round sec
    sign = if n >= 0 then "+" else ""
  in
    sign <> show n <> "s"

formatGeo :: forall r. { country :: Maybe String, region :: Maybe String, city :: Maybe String, postal :: Maybe String | r } -> String
formatGeo ev =
  let
    place = String.joinWith ", " $ Array.catMaybes [ ev.country, ev.region, ev.city ]
  in
    case place, ev.postal of
      "", Nothing -> "—"
      "", Just p -> "(" <> p <> ")"
      pl, Nothing -> pl
      pl, Just p -> pl <> " (" <> p <> ")"

proxyHeaders :: forall r. { xrip :: Maybe String, xff :: Maybe String, via :: Maybe String, forwarded :: Maybe String | r } -> Array (Tuple String String)
proxyHeaders ev =
  Array.catMaybes
    [ map (Tuple "X-Real-Ip") ev.xrip
    , map (Tuple "XFF") ev.xff
    , map (Tuple "Via") ev.via
    , map (Tuple "Forwarded") ev.forwarded
    ]

reparseState :: Boolean -> State -> State
reparseState overwriteHeaders st =
  let
    userTz = if overwriteHeaders then Nothing else nonEmpty st.msTimezone
    parsed = parseMailsuiteText st.msRawText userTz
    nextTz =
      if overwriteHeaders then
        if parsed.detectedTz /= "" then parsed.detectedTz
        else if st.msTimezone == "" then "UTC"
        else st.msTimezone
      else st.msTimezone
    nextSubj =
      if overwriteHeaders && parsed.subject /= "" then parsed.subject
      else st.msSubject
    nextSentTo =
      if overwriteHeaders && parsed.sentTo /= "" then parsed.sentTo
      else st.msSentTo
    subjOverride = nonEmpty nextSubj
    events = map
      (\ev -> ev
        { subject = case ev.subject of
            Just s -> Just s
            Nothing -> subjOverride
        }
      )
      parsed.events
  in
    st
      { msTimezone = nextTz
      , msSubject = nextSubj
      , msSentTo = nextSentTo
      , msParsedEvents = events
      }

loadSettingsAndPixels :: forall o m. MonadAff m => H.HalogenM State Action () o m Unit
loadSettingsAndPixels = do
  settingsRes <- liftAff Api.getSettings
  case settingsRes of
    Left err -> pushToast ToastError ("Failed to load settings: " <> err)
    Right s -> H.modify_ _ { tgEnabled = s.tgEnabled }

  pixelsRes <- liftAff Api.listPixels
  case pixelsRes of
    Left err -> pushToast ToastError ("Failed to load pixels: " <> err)
    Right ps -> H.modify_ _ { pixels = ps, pixelsLoaded = true }

  behaviorsRes <- liftAff Api.listBehaviors
  case behaviorsRes of
    Left err -> pushToast ToastError ("Failed to load behaviors: " <> err)
    Right bs -> H.modify_ _ { behaviors = bs }

loadSelectedEvents :: forall o m. MonadAff m => String -> Boolean -> H.HalogenM State Action () o m Unit
loadSelectedEvents pixelId append = do
  st <- H.get
  let offset = if append then Array.length st.events else 0
  unless append $ H.modify_ _ { selectedPixelId = Just pixelId, events = [], eventsTotal = 0 }
  res <- liftAff $ Api.listEvents pixelId 200 offset
  case res of
    Left err -> pushToast ToastError ("Failed to load events: " <> err)
    Right evRes ->
      H.modify_ \s ->
        let
          nextEvents = if append then s.events <> evRes.events else evRes.events
          metaUpdate =
            if not append then
              case evRes.pixel of
                Just px ->
                  { selectedPixelMeta: Just px
                  , editLabel: fromMaybe "" px.label
                  , editRecipient: fromMaybe "" px.recipient
                  , editNotifyTg: px.notifyTg /= 0
                  }
                Nothing ->
                  { selectedPixelMeta: Nothing
                  , editLabel: ""
                  , editRecipient: ""
                  , editNotifyTg: true
                  }
            else
              { selectedPixelMeta: s.selectedPixelMeta
              , editLabel: s.editLabel
              , editRecipient: s.editRecipient
              , editNotifyTg: s.editNotifyTg
              }
        in
          s
            { selectedPixelId = Just pixelId
            , selectedPixelMeta = metaUpdate.selectedPixelMeta
            , editLabel = metaUpdate.editLabel
            , editRecipient = metaUpdate.editRecipient
            , editNotifyTg = metaUpdate.editNotifyTg
            , events = nextEvents
            , eventsTotal = evRes.total
            }

loadSavedMs :: forall o m. MonadAff m => H.HalogenM State Action () o m Unit
loadSavedMs = do
  st <- H.get
  res <- liftAff $ Api.listMailsuite (nonEmpty st.savedMsFilterPixel)
  case res of
    Left err -> pushToast ToastError ("Failed to load Mailsuite events: " <> err)
    Right rows -> H.modify_ _ { savedMsEvents = rows, savedMsLoaded = true }

processFile :: forall o m. MonadAff m => File.File -> H.HalogenM State Action () o m Unit
processFile file = do
  let fileName = File.name file
  H.modify_ _ { msFileStatus = "Processing file: " <> fileName <> "..." }
  res <- liftAff $ extractFileText file
  case res of
    Left err -> do
      H.modify_ _ { msFileStatus = "Failed to read " <> fileName <> ": " <> err }
      pushToast ToastError ("File parse error: " <> err)
    Right text -> do
      H.modify_ \s -> reparseState true (s { msRawText = text })
      st <- H.get
      let cnt = Array.length st.msParsedEvents
      H.modify_ _ { msFileStatus = "Loaded: " <> fileName <> " — parsed events: " <> show cnt }
      pushToast (if cnt > 0 then ToastSuccess else ToastError) ("Parsed " <> show cnt <> " events")

-- ============================================================================
-- Action Handler
-- ============================================================================

handleAction :: forall o m. MonadAff m => Action -> H.HalogenM State Action () o m Unit
handleAction = case _ of
  Initialize -> loadSettingsAndPixels

  RefreshAll -> do
    loadSettingsAndPixels
    st <- H.get
    case st.selectedPixelId of
      Just pid -> loadSelectedEvents pid false
      Nothing -> pure unit
    when (st.tab == MailsuiteTab) loadSavedMs

  SwitchTab tab -> do
    H.modify_ _ { tab = tab }
    when (tab == MailsuiteTab) loadSavedMs

  ToggleGlobalTg next -> do
    H.modify_ _ { tgEnabled = next }
    res <- liftAff $ Api.setTgEnabled next
    case res of
      Left err -> do
        H.modify_ _ { tgEnabled = not next }
        pushToast ToastError ("Error: " <> err)
      Right _ ->
        pushToast ToastSuccess ("Telegram notifications " <> if next then "enabled" else "disabled")

  SetPixelSearch q -> H.modify_ _ { pixelSearch = q }

  SelectPixel pid append -> loadSelectedEvents pid append

  TogglePixelTg pid next -> do
    res <- liftAff $ Api.updatePixel pid { label: Nothing, recipient: Nothing, notifyTg: Just next }
    case res of
      Left err -> pushToast ToastError ("Error: " <> err)
      Right _ -> do
        let flag = if next then 1 else 0
        H.modify_ \s -> s
          { pixels = map (\p -> if p.id == pid then p { notifyTg = flag } else p) s.pixels
          , editNotifyTg = if s.selectedPixelId == Just pid then next else s.editNotifyTg
          }
        pushToast ToastSuccess ("Telegram for " <> pid <> ": " <> if next then "ON" else "OFF")

  StopClick ev -> H.liftEffect $ stopPropagation ev

  JumpToMailsuite pid -> do
    H.modify_ _ { msPixelId = pid, tab = MailsuiteTab }
    loadSavedMs

  SetEditLabel v -> H.modify_ _ { editLabel = v }
  SetEditRecipient v -> H.modify_ _ { editRecipient = v }
  SetEditNotifyTg v -> H.modify_ _ { editNotifyTg = v }

  SavePixelMeta -> do
    st <- H.get
    case st.selectedPixelId of
      Nothing -> pure unit
      Just pid -> do
        res <- liftAff $ Api.updatePixel pid
          { label: Just st.editLabel
          , recipient: Just st.editRecipient
          , notifyTg: Just st.editNotifyTg
          }
        case res of
          Left err -> pushToast ToastError ("Error: " <> err)
          Right _ -> do
            loadSettingsAndPixels
            pushToast ToastSuccess "Pixel updated"

  ClearPixelMailsuite -> do
    st <- H.get
    case st.selectedPixelId of
      Nothing -> pure unit
      Just pid -> do
        ok <- H.liftEffect $ confirmDialog ("Delete all matched Mailsuite records for pixel \"" <> pid <> "\"?")
        when ok do
          res <- liftAff $ Api.clearMailsuiteForPixel pid
          case res of
            Left err -> pushToast ToastError ("Error: " <> err)
            Right _ -> do
              loadSettingsAndPixels
              loadSelectedEvents pid false
              pushToast ToastSuccess "Mailsuite matches cleared"

  ToggleExpandUa evId ->
    H.modify_ \s ->
      let
        nextSet =
          if Set.member evId s.expandedUaIds then Set.delete evId s.expandedUaIds
          else Set.insert evId s.expandedUaIds
      in
        s { expandedUaIds = nextSet }

  SetMsPixelId v -> H.modify_ _ { msPixelId = v }
  SetMsWindow v -> H.modify_ _ { msWindowStr = v }

  TriggerFileInput -> H.liftEffect $ clickElementById "ms-file-input"

  HandleFileInput ev -> do
    files <- H.liftEffect $ getInputFiles ev
    case Array.head files of
      Just f -> processFile f
      Nothing -> pure unit

  HandleDragOver ev -> do
    H.liftEffect $ preventDefault ev
    H.modify_ _ { msDragOver = true }

  HandleDragLeave ev -> do
    H.liftEffect $ preventDefault ev
    H.modify_ _ { msDragOver = false }

  HandleDrop ev -> do
    H.liftEffect $ preventDefault ev
    H.modify_ _ { msDragOver = false }
    files <- H.liftEffect $ getDraggedFiles ev
    case Array.head files of
      Just f -> processFile f
      Nothing -> pure unit

  SetMsRawText v -> H.modify_ \s -> reparseState true (s { msRawText = v })
  SetMsTimezone v -> H.modify_ \s -> reparseState false (s { msTimezone = v })
  SetMsSubject v -> H.modify_ \s -> reparseState false (s { msSubject = v })
  SetMsSentTo v -> H.modify_ _ { msSentTo = v }
  SetMsUpdateMeta v -> H.modify_ _ { msUpdateMeta = v }
  SetMsSaveUnmatched v -> H.modify_ _ { msSaveUnmatched = v }

  RunMatch commit -> do
    st <- H.get
    let pid = String.trim st.msPixelId
    when (pid /= "" && Array.length st.msParsedEvents > 0) do
      H.modify_ _ { msMatching = true }
      let win = fromMaybe 120 (Int.fromString st.msWindowStr)
      res <- liftAff $ Api.matchMailsuite
        { pixelId: pid
        , windowSecs: win
        , commit
        , saveUnmatched: st.msSaveUnmatched
        , updatePixelMeta: st.msUpdateMeta
        , subject: nonEmpty st.msSubject
        , sentTo: nonEmpty st.msSentTo
        , events: st.msParsedEvents
        }
      H.modify_ _ { msMatching = false }
      case res of
        Left err -> pushToast ToastError ("Matching error: " <> err)
        Right mRes -> do
          H.modify_ _ { msResult = Just mRes }
          when commit do
            pushToast ToastSuccess ("Saved " <> show mRes.insertedCount <> " records to DB")
            loadSettingsAndPixels
            loadSavedMs
            st2 <- H.get
            when (st2.selectedPixelId == Just mRes.pixelId) do
              loadSelectedEvents mRes.pixelId false

  ClearMsForm -> do
    H.liftEffect $ resetInputValueById "ms-file-input"
    H.modify_ _
      { msRawText = ""
      , msTimezone = ""
      , msSubject = ""
      , msSentTo = ""
      , msFileStatus = defaultFileStatus
      , msParsedEvents = []
      , msResult = Nothing
      }

  SetSavedMsFilter v -> H.modify_ _ { savedMsFilterPixel = v }

  LoadSavedMailsuite -> loadSavedMs

  DeleteMailsuiteEvent id -> do
    res <- liftAff $ Api.deleteMailsuiteById id
    case res of
      Left err -> pushToast ToastError ("Error: " <> err)
      Right _ -> do
        loadSavedMs
        loadSettingsAndPixels
        st <- H.get
        case st.selectedPixelId of
          Just pid -> loadSelectedEvents pid false
          Nothing -> pure unit
        pushToast ToastSuccess "Record deleted"

  RebuildBehaviors -> do
    H.modify_ _ { rebuildingBehaviors = true }
    res <- liftAff Api.rebuildBehaviors
    H.modify_ _ { rebuildingBehaviors = false }
    case res of
      Left err -> pushToast ToastError ("Failed to rebuild behaviors: " <> err)
      Right out -> do
        H.modify_ _ { behaviors = out.behaviors }
        pushToast ToastSuccess ("Rebuilt behaviors for " <> show out.rebuiltCount <> " recipients")

-- ============================================================================
-- View
-- ============================================================================

cls :: forall r i. String -> HP.IProp (class :: String | r) i
cls = HP.class_ <<< H.ClassName

render :: forall m. State -> H.ComponentHTML Action () m
render st =
  HH.div_
    [ renderHeader st
    , HH.main_
        [ HH.datalist [ HP.id "pixels-datalist" ]
            (map (\p -> HH.option [ HP.value p.id ] [ HH.text (fromMaybe (fromMaybe "" p.recipient) p.label) ]) st.pixels)
        , case st.tab of
            PixelsTab -> renderPixelsTab st
            MailsuiteTab -> renderMailsuiteTab st
        ]
    , renderToast st.toast
    ]

renderHeader :: forall m. State -> H.ComponentHTML Action () m
renderHeader st =
  HH.header_
    [ HH.div [ cls "brand" ]
        [ HH.span [ cls "brand-dot" ] []
        , HH.span_ [ HH.text "Emails Tracker" ]
        , HH.span [ cls "badge badge-muted" ] [ HH.text "/admin" ]
        ]
    , HH.div [ cls "header-controls" ]
        [ HH.div [ cls "tabs" ]
            [ HH.button
                [ cls (if st.tab == PixelsTab then "tab-btn active" else "tab-btn")
                , HE.onClick \_ -> SwitchTab PixelsTab
                ]
                [ HH.text "Pixels & Events" ]
            , HH.button
                [ cls (if st.tab == MailsuiteTab then "tab-btn active" else "tab-btn")
                , HE.onClick \_ -> SwitchTab MailsuiteTab
                ]
                [ HH.text "Mailsuite Matching" ]
            ]
        , HH.div
            [ cls "tg-global"
            , HP.title "Global Telegram notifications toggle (settings table)"
            ]
            [ HH.span [ cls "small muted" ] [ HH.text "Telegram:" ]
            , HH.label [ cls "switch" ]
                [ HH.input
                    [ HP.type_ HP.InputCheckbox
                    , HP.checked st.tgEnabled
                    , HE.onChecked ToggleGlobalTg
                    ]
                , HH.span [ cls "slider" ] []
                ]
            , HH.span
                [ cls ("badge " <> if st.tgEnabled then "badge-green" else "badge-red") ]
                [ HH.text (if st.tgEnabled then "ON" else "OFF") ]
            ]
        , HH.button
            [ cls "btn btn-sm"
            , HE.onClick \_ -> RefreshAll
            ]
            [ HH.text "↻ Refresh" ]
        ]
    ]

renderPixelsTab :: forall m. State -> H.ComponentHTML Action () m
renderPixelsTab st =
  let
    q = String.toLower (String.trim st.pixelSearch)
    matchesSearch p =
      q == ""
        || String.contains (Pattern q) (String.toLower p.id)
        || String.contains (Pattern q) (String.toLower (fromMaybe "" p.label))
        || String.contains (Pattern q) (String.toLower (fromMaybe "" p.recipient))
    filtered = Array.filter matchesSearch st.pixels
  in
    HH.section_
      [ HH.div [ cls "card" ]
          [ HH.div [ cls "card-header" ]
              [ HH.div_
                  [ HH.h2 [ cls "card-title" ]
                      [ HH.text "Pixels"
                      , HH.span [ cls "badge badge-muted" ] [ HH.text (show (Array.length st.pixels)) ]
                      ]
                  , HH.div [ cls "small muted card-subtitle" ]
                      [ HH.text "Pixels are created automatically on the first tracked event (manual creation is disabled)." ]
                  ]
              , HH.div [ cls "search-box" ]
                  [ HH.input
                      [ HP.type_ HP.InputText
                      , HP.placeholder "Search by ID, label, or recipient..."
                      , HP.value st.pixelSearch
                      , HE.onValueInput SetPixelSearch
                      ]
                  ]
              ]
          , HH.div [ cls "table-wrap" ]
              [ HH.table_
                  [ HH.thead_
                      [ HH.tr_
                          [ HH.th_ [ HH.text "Pixel (ID)" ]
                          , HH.th_ [ HH.text "Label / Recipient" ]
                          , HH.th_ [ HH.text "Events" ]
                          , HH.th_ [ HH.text "Mailsuite" ]
                          , HH.th_ [ HH.text "Last Event" ]
                          , HH.th_ [ HH.text "Telegram" ]
                          , HH.th_ []
                          ]
                      ]
                  , HH.tbody_ $
                      if not st.pixelsLoaded then
                        [ HH.tr_ [ HH.td [ HP.colSpan 7, cls "muted" ] [ HH.text "Loading..." ] ] ]
                      else if Array.null filtered then
                        [ HH.tr_ [ HH.td [ HP.colSpan 7, cls "muted" ] [ HH.text "No pixels yet. They will appear automatically on the first request." ] ] ]
                      else
                        map (renderPixelRow st) filtered
                  ]
              ]
          ]
      , case st.selectedPixelId of
          Nothing -> HH.text ""
          Just pid -> renderEventsCard st pid
      ]

renderPixelRow :: forall m. State -> PixelSummary -> H.ComponentHTML Action () m
renderPixelRow st p =
  let
    isSelected = st.selectedPixelId == Just p.id
    tgOn = p.notifyTg /= 0
    rowCls = if isSelected then "clickable selected" else "clickable"
    switchCls = if st.tgEnabled then "switch" else "switch dimmed"
    tgTitle =
      if st.tgEnabled then "Telegram notifications for this pixel"
      else "Global Telegram notifications are OFF"
    metaNodes = Array.catMaybes
      [ map (\l -> HH.div_ [ HH.text l ]) p.label
      , map (\r -> HH.div [ cls "small muted recipient-list" ] (renderRecipientList st.behaviors r)) p.recipient
      ]
  in
    HH.tr
      [ cls rowCls
      , HE.onClick \_ -> SelectPixel p.id false
      ]
      [ HH.td [ cls "mono" ] [ HH.strong_ [ HH.text p.id ] ]
      , HH.td_ $
          if Array.null metaNodes then [ HH.span [ cls "muted" ] [ HH.text "—" ] ]
          else metaNodes
      , HH.td_ [ HH.span [ cls "badge badge-blue" ] [ HH.text (show p.eventCount) ] ]
      , HH.td_
          [ if p.matchedCount > 0 then
              HH.span [ cls "badge badge-green" ] [ HH.text (show p.matchedCount) ]
            else
              HH.span [ cls "muted" ] [ HH.text "0" ]
          ]
      , HH.td_
          [ HH.div_ [ HH.text (maybe "—" formatLocalTime p.lastEventUtc) ]
          , HH.div [ cls "small muted mono" ] [ HH.text (fromMaybe "" p.lastEventUtc) ]
          ]
      , HH.td [ HE.onClick (StopClick <<< MouseEvent.toEvent) ]
          [ HH.label [ cls switchCls, HP.title tgTitle ]
              [ HH.input
                  [ HP.type_ HP.InputCheckbox
                  , HP.checked tgOn
                  , HE.onChecked (TogglePixelTg p.id)
                  ]
              , HH.span [ cls "slider" ] []
              ]
          ]
      , HH.td [ cls "nowrap", HE.onClick (StopClick <<< MouseEvent.toEvent) ]
          [ HH.button
              [ cls "btn btn-sm"
              , HE.onClick \_ -> SelectPixel p.id false
              ]
              [ HH.text "Events" ]
          , HH.text " "
          , HH.button
              [ cls "btn btn-sm"
              , HP.title "Open Mailsuite matching for this pixel"
              , HE.onClick \_ -> JumpToMailsuite p.id
              ]
              [ HH.text "Mailsuite" ]
          ]
      ]

renderEventsCard :: forall m. State -> String -> H.ComponentHTML Action () m
renderEventsCard st pid =
  let
    createdText = case st.selectedPixelMeta of
      Just px -> "Created: " <> formatLocalTime px.createdAt <> " (" <> px.createdAt <> ")"
      Nothing -> ""
    hasMore = Array.length st.events < st.eventsTotal
  in
    HH.div [ cls "card" ]
      [ HH.div [ cls "card-header" ]
          [ HH.div_
              [ HH.h2 [ cls "card-title" ]
                  [ HH.text "Pixel Events:"
                  , HH.span [ cls "mono" ] [ HH.text pid ]
                  , HH.span [ cls "badge badge-blue" ] [ HH.text (show (Array.length st.events) <> " / " <> show st.eventsTotal) ]
                  ]
              , HH.div [ cls "small muted" ] [ HH.text createdText ]
              ]
          , HH.div [ cls "actions-row" ]
              [ HH.button
                  [ cls "btn btn-primary btn-sm"
                  , HE.onClick \_ -> JumpToMailsuite pid
                  ]
                  [ HH.text "Match Mailsuite →" ]
              , HH.button
                  [ cls "btn btn-danger btn-sm"
                  , HP.title "Delete matched Mailsuite records for this pixel"
                  , HE.onClick \_ -> ClearPixelMailsuite
                  ]
                  [ HH.text "Clear Mailsuite Matches" ]
              , HH.button
                  [ cls "btn btn-sm"
                  , HE.onClick \_ -> SelectPixel pid false
                  ]
                  [ HH.text "↻ Events" ]
              ]
          ]
      , HH.div [ cls "inline-edit" ]
          [ HH.div [ cls "field" ]
              [ HH.label [ HP.for "edit-pixel-label" ] [ HH.text "Label / Email Subject" ]
              , HH.input
                  [ HP.id "edit-pixel-label"
                  , HP.type_ HP.InputText
                  , HP.placeholder "e.g. Q3 Project Update..."
                  , HP.value st.editLabel
                  , HE.onValueInput SetEditLabel
                  ]
              ]
          , HH.div [ cls "field" ]
              [ HH.label [ HP.for "edit-pixel-recipient" ] [ HH.text "Recipient" ]
              , HH.input
                  [ HP.id "edit-pixel-recipient"
                  , HP.type_ HP.InputText
                  , HP.placeholder "e.g. alice@example.com"
                  , HP.value st.editRecipient
                  , HE.onValueInput SetEditRecipient
                  ]
              ]
          , HH.div [ cls "pixel-tg-field" ]
              [ HH.span [ cls "small muted" ] [ HH.text "Pixel TG:" ]
              , HH.label [ cls (if st.tgEnabled then "switch" else "switch dimmed") ]
                  [ HH.input
                      [ HP.type_ HP.InputCheckbox
                      , HP.checked st.editNotifyTg
                      , HE.onChecked SetEditNotifyTg
                      ]
                  , HH.span [ cls "slider" ] []
                  ]
              ]
          , HH.button
              [ cls "btn btn-primary"
              , HE.onClick \_ -> SavePixelMeta
              ]
              [ HH.text "Save" ]
          ]
      , HH.div [ cls "table-wrap" ]
          [ HH.table_
              [ HH.thead_
                  [ HH.tr_
                      [ HH.th_ [ HH.text "Time / Path" ]
                      , HH.th_ [ HH.text "Mailsuite Match" ]
                      , HH.th_ [ HH.text "IP / Proxy Headers" ]
                      , HH.th_ [ HH.text "Location" ]
                      , HH.th_ [ HH.text "ISP / ASN" ]
                      , HH.th_ [ HH.text "UA / Lang / Referer" ]
                      ]
                  ]
              , HH.tbody_ $
                  if Array.null st.events then
                    [ HH.tr_ [ HH.td [ HP.colSpan 6, cls "muted" ] [ HH.text "No events" ] ] ]
                  else
                    map (renderEventRow st.behaviors (st.selectedPixelMeta >>= _.recipient) st.expandedUaIds) st.events
              ]
          ]
      , if hasMore then
          HH.div [ cls "center-row" ]
            [ HH.button
                [ cls "btn"
                , HE.onClick \_ -> SelectPixel pid true
                ]
                [ HH.text "Load More" ]
            ]
        else
          HH.text ""
      ]

renderProxyList :: forall r m. { xrip :: Maybe String, xff :: Maybe String, via :: Maybe String, forwarded :: Maybe String | r } -> H.ComponentHTML Action () m
renderProxyList ev =
  let items = proxyHeaders ev
  in
    if Array.null items then HH.text ""
    else
      HH.div [ cls "kv-list" ] $
        map (\(Tuple k v) -> HH.div [ cls "kv-item mono" ] [ HH.span [ cls "kv-key" ] [ HH.text (k <> ":") ], HH.text v ]) items

clientColor :: String -> String
clientColor = case _ of
  "google" -> "#93c5fd"
  "yahoo" -> "#c4b5fd"
  "apple_mpp" -> "#fda4af"
  "apple_mail" -> "#fdba74"
  "proton" -> "#a5b4fc"
  "outlook" -> "#67e8f9"
  "fastmail" -> "#6ee7b7"
  "yandex" -> "#fde68a"
  "mailru" -> "#5eead4"
  "ddg" -> "#fca5a5"
  "gmail_ui" -> "#cbd5e1"
  "bot" -> "#f0abfc"
  _ -> "#94a3b8"

fmtPct :: Number -> String
fmtPct prob =
  let
    tenths = Int.round (prob * 1000.0)
    whole = tenths / 10
    rem = tenths `mod` 10
  in
    if rem == 0 then show whole <> "%"
    else show whole <> "." <> show rem <> "%"

isEmailLike :: String -> Boolean
isEmailLike s =
  if s == "" || String.contains (Pattern " ") s then false
  else case String.split (Pattern "@") s of
    [ local, domain ] -> local /= "" && domain /= "" && String.contains (Pattern ".") domain
    _ -> false

-- Extracts exact email without canonicalization (preserves case, dots, and +tags)
extractExactEmail :: String -> Maybe String
extractExactEmail raw =
  let
    trimmed = String.trim raw
  in
    case String.indexOf (Pattern "<") trimmed of
      Just lt ->
        let afterLt = String.drop (lt + 1) trimmed
        in case String.indexOf (Pattern ">") afterLt of
          Just gt ->
            let inner = String.trim (String.take gt afterLt)
            in if isEmailLike inner then Just inner else Nothing
          Nothing -> Nothing
      Nothing ->
        let
          tokens = String.split (Pattern " ") trimmed
            # map (String.trim <<< String.replaceAll (Pattern ",") (String.Replacement "") <<< String.replaceAll (Pattern ";") (String.Replacement ""))
        in
          Array.find isEmailLike tokens

parseRecipientList :: String -> Array { display :: String, email :: Maybe String, raw :: String }
parseRecipientList raw =
  String.split (Pattern ",") raw
    # Array.concatMap (String.split (Pattern ";"))
    # map String.trim
    # Array.filter (_ /= "")
    # map \part ->
        let
          em = extractExactEmail part
          disp = case String.indexOf (Pattern "<") part of
            Just lt -> String.trim (String.take lt part)
            Nothing -> ""
        in
          { display: disp, email: em, raw: part }

resolveExactEmail :: Maybe String -> Maybe String -> Maybe String -> Maybe String
resolveExactEmail storedEmail displayOrEmail contextList =
  let
    directKey = case storedEmail >>= extractExactEmail of
      Just e -> Just e
      Nothing -> displayOrEmail >>= extractExactEmail
    fromContext = case contextList of
      Nothing -> Nothing
      Just ctx ->
        let
          entries = parseRecipientList ctx
          withEmail = Array.mapMaybe (\e -> map (\em -> { display: e.display, email: em }) e.email) entries
          q = String.toLower (String.trim (fromMaybe "" displayOrEmail))
        in
          if q == "" || q == "one of the recipients" || q == "unknown" then
            case withEmail of
              [ single ] -> Just single.email
              _ -> Nothing
          else
            let
              exact = Array.filter (\e -> String.toLower e.display == q) withEmail
            in
              case exact of
                [ m ] -> Just m.email
                _ ->
                  let
                    partial = Array.filter
                      (\e -> String.contains (Pattern q) (String.toLower e.display) || String.toLower (fromMaybe "" (Array.head (String.split (Pattern "@") e.email))) == q)
                      withEmail
                  in
                    case partial of
                      [ m ] -> Just m.email
                      _ -> case withEmail of
                        [ single ] -> Just single.email
                        _ -> Nothing
  in
    case directKey of
      Just k -> Just k
      Nothing -> fromContext

buildConicGradient :: Array ClientBehavior -> String
buildConicGradient clients =
  let
    step acc c =
      let
        start = acc.pct
        end = Number.min 100.0 (start + c.probability * 100.0)
        seg = clientColor c.id <> " " <> show start <> "% " <> show end <> "%"
      in
        { pct: end, segs: Array.snoc acc.segs seg }
    res = foldl step { pct: 0.0, segs: [] } clients
  in
    if Array.null res.segs then "conic-gradient(#94a3b8 0% 100%)"
    else "conic-gradient(" <> String.joinWith ", " res.segs <> ")"

renderBehaviorDisk :: forall m. RecipientBehavior -> H.ComponentHTML Action () m
renderBehaviorDisk b =
  let
    grad = buildConicGradient b.clients
    nativeSummary =
      b.email <> " (" <> show b.totalEvents <> " matched)\n"
        <> String.joinWith "\n"
            (map (\c -> c.label <> ": " <> fmtPct c.probability <> " (last: " <> formatLocalTime c.lastUtc <> ")") b.clients)
  in
    HH.span
      [ cls "behavior-wrap"
      , HP.tabIndex 0
      , HP.title nativeSummary
      ]
      [ HH.span
          [ cls "behavior-disk"
          , HP.attr (H.AttrName "style") ("background: " <> grad <> ";")
          ]
          []
      , HH.div [ cls "behavior-tip" ]
          [ HH.div [ cls "behavior-tip-header" ]
              [ HH.span [ cls "mono" ] [ HH.text b.email ]
              , HH.span [ cls "muted" ] [ HH.text (" · " <> show b.totalEvents) ]
              ]
          , HH.div [ cls "behavior-tip-rows" ] $
              map renderTipRow b.clients
          ]
      ]
  where
  renderTipRow c =
    HH.div [ cls "behavior-tip-row" ]
      [ HH.span
          [ cls "behavior-tip-dot"
          , HP.attr (H.AttrName "style") ("background: " <> clientColor c.id <> ";")
          ]
          []
      , HH.span [ cls "behavior-tip-label" ] [ HH.text c.label ]
      , HH.span [ cls "behavior-tip-pct mono" ] [ HH.text (fmtPct c.probability) ]
      , HH.span [ cls "behavior-tip-time muted" ] [ HH.text (formatLocalTime c.lastUtc) ]
      ]

renderRecipientWithBehavior :: forall m. BehaviorMap -> Maybe String -> Maybe String -> Maybe String -> H.ComponentHTML Action () m
renderRecipientWithBehavior behaviors storedEmail labelOpt contextList =
  let
    resolvedEmail = resolveExactEmail storedEmail labelOpt contextList
    displayText = fromMaybe (fromMaybe "—" labelOpt) resolvedEmail
    beh = resolvedEmail >>= (\k -> Map.lookup k behaviors)
    titleProps = case labelOpt of
      Just raw | raw /= displayText -> [ HP.title raw ]
      _ -> []
  in
    HH.span [ cls "recipient-with-disk" ]
      ( [ HH.span titleProps [ HH.text displayText ] ]
          <> case beh of
              Just b -> [ renderBehaviorDisk b ]
              Nothing -> []
      )

renderRecipientList :: forall m. BehaviorMap -> String -> Array (H.ComponentHTML Action () m)
renderRecipientList behaviors raw =
  let
    entries = parseRecipientList raw
    lastIdx = Array.length entries - 1
    renderEntry idx entry =
      let
        beh = entry.email >>= (\em -> Map.lookup em behaviors)
        shown = fromMaybe entry.raw entry.email
        titleProps = if entry.display /= "" then [ HP.title entry.raw ] else []
        sep = if idx < lastIdx then [ HH.text ", " ] else []
      in
        HH.span [ cls "recipient-with-disk" ]
          ( [ HH.span titleProps [ HH.text shown ] ]
              <> (case beh of
                    Just b -> [ renderBehaviorDisk b ]
                    Nothing -> [])
              <> sep
          )
  in
    if Array.null entries then [ HH.text raw ]
    else Array.mapWithIndex renderEntry entries

renderProviderTags :: forall m. Array ProviderTag -> H.ComponentHTML Action () m
renderProviderTags tags =
  if Array.null tags then HH.text ""
  else
    HH.div [ cls "provider-tags" ] $
      map (\t -> HH.span [ cls ("provider-tag tag-" <> t.id) ] [ HH.text t.label ]) tags

renderEventRow :: forall m. BehaviorMap -> Maybe String -> Set.Set Int -> EventWithMatch -> H.ComponentHTML Action () m
renderEventRow behaviors pixelRecipientCtx expanded ev =
  let
    isExp = Set.member ev.id expanded
    msNode = case ev.msId of
      Nothing -> HH.span [ cls "muted" ] [ HH.text "—" ]
      Just _ ->
        let
          delta = map (\mTs -> ev.ts - mTs) ev.msTs
          evType = fromMaybe "open" ev.msEventType
        in
          HH.div [ HP.title (fromMaybe "" ev.msSubject) ]
            [ HH.span [ cls "badge badge-green" ] [ HH.text (evType <> " " <> fmtDelta delta) ]
            , HH.div [ cls "ms-recipient" ]
                [ renderRecipientWithBehavior behaviors ev.msRecipientEmail (Just (fromMaybe "Unknown" ev.msRecipient)) pixelRecipientCtx ]
            , HH.div [ cls "small muted mono" ] [ HH.text (fromMaybe "" ev.msTimeUtc) ]
            ]
    ispLine = case ev.isp of
      Nothing -> [ HH.text "—" ]
      Just org -> case ev.asn of
        Nothing -> [ HH.text org ]
        Just a -> [ HH.text org, HH.text " ", HH.span [ cls "muted" ] [ HH.text ("(AS" <> show a <> ")") ] ]
    ispCell =
      [ HH.div_ ispLine
      , renderProviderTags ev.tags
      ]
    extraClient = Array.catMaybes
      [ map (\l -> HH.div [ cls "kv-item" ] [ HH.span [ cls "kv-key" ] [ HH.text "Lang:" ], HH.span [ cls "mono" ] [ HH.text l ] ]) ev.lang
      , map (\r -> HH.div [ cls "kv-item" ] [ HH.span [ cls "kv-key" ] [ HH.text "Referer:" ], HH.span [ cls "mono" ] [ HH.text r ] ]) ev.referer
      ]
  in
    HH.tr_
      [ HH.td [ cls "nowrap" ]
          [ HH.div_ [ HH.text (formatLocalTime ev.timeUtc) ]
          , HH.div [ cls "small muted mono" ] [ HH.text ev.timeUtc ]
          , case ev.path of
              Just p -> HH.div [ cls "small mono path-tag" ] [ HH.text p ]
              Nothing -> HH.text ""
          ]
      , HH.td_ [ msNode ]
      , HH.td [ cls "col-ip" ]
          [ HH.div [ cls "mono" ] [ HH.strong_ [ HH.text (fromMaybe "—" ev.ip) ] ]
          , renderProxyList ev
          ]
      , HH.td_ [ HH.text (formatGeo ev) ]
      , HH.td_ ispCell
      , HH.td [ cls "col-client" ]
          [ HH.div
              [ cls (if isExp then "ua-cell mono expanded" else "ua-cell mono")
              , HP.title (fromMaybe "" ev.ua)
              , HE.onClick \_ -> ToggleExpandUa ev.id
              ]
              [ HH.text (fromMaybe "—" ev.ua) ]
          , if Array.null extraClient then HH.text ""
            else HH.div [ cls "kv-list" ] extraClient
          ]
      ]

-- ============================================================================
-- Mailsuite Tab
-- ============================================================================

renderMailsuiteTab :: forall m. State -> H.ComponentHTML Action () m
renderMailsuiteTab st =
  let
    parsedCount = Array.length st.msParsedEvents
    canMatch = String.trim st.msPixelId /= "" && parsedCount > 0 && not st.msMatching
  in
    HH.section_
      [ HH.div [ cls "card" ]
          [ HH.div [ cls "card-header" ]
              [ HH.div_
                  [ HH.h2 [ cls "card-title" ] [ HH.text "Match Mailsuite Events to a Pixel" ]
                  , HH.div [ cls "small muted" ]
                      [ HH.text "Upload a Mailsuite Email Delivery Certificate PDF, CSV, or paste tracking history text, and specify the target pixel name manually." ]
                  ]
              , HH.button
                  [ cls "btn btn-sm"
                  , HP.disabled st.rebuildingBehaviors
                  , HP.title "Idempotently recompute recipient behavior probabilities from all matched Mailsuite events"
                  , HE.onClick \_ -> RebuildBehaviors
                  ]
                  [ HH.text (if st.rebuildingBehaviors then "Rebuilding..." else "↻ Rebuild Behaviors") ]
              ]
          , HH.div [ cls "grid-2" ]
              [ HH.div [ cls "field" ]
                  [ HH.label [ HP.for "ms-pixel-id" ] [ HH.text "Pixel Name (manual input or pick from list) *" ]
                  , HH.input
                      [ HP.id "ms-pixel-id"
                      , HP.type_ HP.InputText
                      , HP.attr (H.AttrName "list") "pixels-datalist"
                      , HP.placeholder "e.g. img/2026-07-followup.png or go/link1"
                      , HP.value st.msPixelId
                      , HE.onValueInput SetMsPixelId
                      ]
                  ]
              , HH.div [ cls "field" ]
                  [ HH.label [ HP.for "ms-window" ] [ HH.text "Match Window (± seconds from event minute)" ]
                  , HH.div [ cls "window-row" ]
                      [ HH.input
                          [ HP.id "ms-window"
                          , cls "window-input"
                          , HP.type_ HP.InputNumber
                          , HP.value st.msWindowStr
                          , HE.onValueInput SetMsWindow
                          ]
                      , HH.div [ cls "pill-group" ]
                          [ presetBtn "60" "60s"
                          , presetBtn "120" "2m"
                          , presetBtn "300" "5m"
                          , presetBtn "600" "10m"
                          ]
                      ]
                  ]
              ]
          , HH.div
              [ cls (if st.msDragOver then "dropzone dragover" else "dropzone")
              , HE.onClick \_ -> TriggerFileInput
              , HE.handler (EventType "dragover") HandleDragOver
              , HE.handler (EventType "dragleave") HandleDragLeave
              , HE.handler (EventType "drop") HandleDrop
              ]
              [ HH.input
                  [ HP.id "ms-file-input"
                  , cls "hidden"
                  , HP.type_ HP.InputFile
                  , HP.attr (H.AttrName "accept") ".pdf,.csv,.txt,application/pdf,text/csv,text/plain"
                  , HE.onChange HandleFileInput
                  , HE.onClick (StopClick <<< MouseEvent.toEvent)
                  ]
              , HH.div [ cls "dropzone-title" ]
                  [ HH.text "Drop a Mailsuite PDF / CSV here or click to choose a file" ]
              , HH.div [ cls "small muted" ] [ HH.text st.msFileStatus ]
              ]
          , HH.div [ cls "field field-spaced" ]
              [ HH.label [ HP.for "ms-raw-text" ] [ HH.text "Extracted / Pasted Mailsuite Text (editable)" ]
              , HH.textarea
                  [ HP.id "ms-raw-text"
                  , HP.placeholder "Subject Follow-up: ...\nTimezone America/Toronto\nSent to Alice <alice@example.com>\nTracking history\nOpened on 20 Aug, 2026 at 5:38 PM by Alice"
                  , HP.value st.msRawText
                  , HE.onValueInput SetMsRawText
                  ]
              ]
          , HH.div [ cls "grid-3" ]
              [ HH.div [ cls "field" ]
                  [ HH.label [ HP.for "ms-timezone" ] [ HH.text "Certificate Timezone (IANA)" ]
                  , HH.input
                      [ HP.id "ms-timezone"
                      , HP.type_ HP.InputText
                      , HP.placeholder "America/Toronto or UTC"
                      , HP.value st.msTimezone
                      , HE.onValueInput SetMsTimezone
                      ]
                  ]
              , HH.div [ cls "field" ]
                  [ HH.label [ HP.for "ms-subject" ] [ HH.text "Subject" ]
                  , HH.input
                      [ HP.id "ms-subject"
                      , HP.type_ HP.InputText
                      , HP.placeholder "Auto-detected from PDF"
                      , HP.value st.msSubject
                      , HE.onValueInput SetMsSubject
                      ]
                  ]
              , HH.div [ cls "field" ]
                  [ HH.label [ HP.for "ms-sent-to" ] [ HH.text "Sent To" ]
                  , HH.input
                      [ HP.id "ms-sent-to"
                      , HP.type_ HP.InputText
                      , HP.placeholder "Auto-detected from PDF"
                      , HP.value st.msSentTo
                      , HE.onValueInput SetMsSentTo
                      ]
                  ]
              ]
          , HH.div [ cls "checkbox-row" ]
              [ HH.label_
                  [ HH.input
                      [ HP.type_ HP.InputCheckbox
                      , HP.checked st.msUpdateMeta
                      , HE.onChecked SetMsUpdateMeta
                      ]
                  , HH.text "Update pixel label and recipient from PDF"
                  ]
              , HH.label_
                  [ HH.input
                      [ HP.type_ HP.InputCheckbox
                      , HP.checked st.msSaveUnmatched
                      , HE.onChecked SetMsSaveUnmatched
                      ]
                  , HH.text "Also save unmatched Mailsuite events"
                  ]
              , HH.span
                  [ cls ("badge " <> if parsedCount > 0 then "badge-green" else "badge-muted") ]
                  [ HH.text ("Parsed events: " <> show parsedCount) ]
              ]
          , HH.div [ cls "actions-bar" ]
              [ HH.button
                  [ cls "btn btn-primary"
                  , HP.disabled (not canMatch)
                  , HE.onClick \_ -> RunMatch false
                  ]
                  [ HH.text "Preview Matches" ]
              , HH.button
                  [ cls "btn btn-success"
                  , HP.disabled (not canMatch)
                  , HE.onClick \_ -> RunMatch true
                  ]
                  [ HH.text "Save Matches to DB" ]
              , HH.button
                  [ cls "btn"
                  , HE.onClick \_ -> ClearMsForm
                  ]
                  [ HH.text "Clear Form" ]
              ]
          ]
      , case st.msResult of
          Nothing -> HH.text ""
          Just res -> renderMatchResultsCard st.behaviors (nonEmpty st.msSentTo) st.expandedUaIds res
      , renderSavedMailsuiteCard st
      ]
  where
  presetBtn secs label =
    HH.button
      [ cls "btn btn-sm"
      , HP.type_ HP.ButtonButton
      , HE.onClick \_ -> SetMsWindow secs
      ]
      [ HH.text label ]

renderMatchResultsCard :: forall m. BehaviorMap -> Maybe String -> Set.Set Int -> MatchResponse -> H.ComponentHTML Action () m
renderMatchResultsCard behaviors sentToCtx expanded res =
  HH.div [ cls "card" ]
    [ HH.div [ cls "card-header" ]
        [ HH.h2 [ cls "card-title" ]
            [ HH.text $
                if res.committed then "Saved Matches for \"" <> res.pixelId <> "\""
                else "Match Preview for \"" <> res.pixelId <> "\""
            ]
        ]
    , if not res.pixelExists then
        HH.div [ cls "alert alert-amber" ]
          [ HH.text "Pixel "
          , HH.span [ cls "mono" ] [ HH.text res.pixelId ]
          , HH.text " does not exist in the pixels table yet (no events recorded). Verify the pixel name or save events as unmatched."
          ]
      else if res.totalPixelEvents == 0 then
        HH.div [ cls "alert alert-amber" ]
          [ HH.text "Pixel "
          , HH.span [ cls "mono" ] [ HH.text res.pixelId ]
          , HH.text " currently has 0 recorded events."
          ]
      else if res.committed then
        HH.div [ cls "alert alert-blue" ]
          [ HH.text "Inserted into "
          , HH.span [ cls "mono" ] [ HH.text "mailsuite_events" ]
          , HH.text ": "
          , HH.strong_ [ HH.text (show res.insertedCount) ]
          , HH.text "."
          ]
      else
        HH.text ""
    , HH.div [ cls "stats-row" ]
        [ statBox "stat-val" res.totalIncoming "From Mailsuite"
        , statBox "stat-val stat-val-green" res.matchedCount "New Matches"
        , statBox "stat-val stat-val-blue" res.alreadyMatchedCount "Already Saved"
        , statBox "stat-val stat-val-amber" res.unmatchedCount "Unmatched"
        , statBox "stat-val" res.totalPixelEvents "Pixel Events"
        ]
    , HH.div [ cls "table-wrap" ]
        [ HH.table_
            [ HH.thead_
                [ HH.tr_
                    [ HH.th_ [ HH.text "Status" ]
                    , HH.th_ [ HH.text "Mailsuite Time (UTC / Local)" ]
                    , HH.th_ [ HH.text "Type" ]
                    , HH.th_ [ HH.text "Recipient" ]
                    , HH.th_ [ HH.text "Δ sec" ]
                    , HH.th_ [ HH.text "Matched Pixel Event (Time, IP, Geo, ISP)" ]
                    ]
                ]
            , HH.tbody_ (map (renderMatchedItemRow behaviors sentToCtx expanded) res.items)
            ]
        ]
    ]
  where
  statBox valCls n lbl =
    HH.div [ cls "stat-box" ]
      [ HH.div [ cls valCls ] [ HH.text (show n) ]
      , HH.div [ cls "stat-label" ] [ HH.text lbl ]
      ]

renderMatchedItemRow :: forall m. BehaviorMap -> Maybe String -> Set.Set Int -> MatchedItem -> H.ComponentHTML Action () m
renderMatchedItemRow behaviors sentToCtx expanded item =
  let
    inc = item.incoming
    statusNode = case item.status of
      "matched" -> HH.span [ cls "badge badge-green" ] [ HH.text "Matched" ]
      "already_matched" -> HH.span [ cls "badge badge-blue" ] [ HH.text "Already Saved" ]
      "unmatched" -> HH.span [ cls "badge badge-amber" ] [ HH.text "Unmatched" ]
      "duplicate_unmatched" -> HH.span [ cls "badge badge-muted" ] [ HH.text "Duplicate (Unmatched)" ]
      other -> HH.span [ cls "badge badge-muted" ] [ HH.text other ]
    evNode = case item.matchedEvent of
      Nothing -> HH.span [ cls "muted" ] [ HH.text "—" ]
      Just ev -> renderMatchedPixelEvent expanded ev
  in
    HH.tr_
      [ HH.td_ [ statusNode ]
      , HH.td [ cls "nowrap" ]
          [ HH.div_ [ HH.text (formatLocalTime inc.timeUtc) ]
          , HH.div [ cls "small muted mono" ] [ HH.text inc.timeUtc ]
          ]
      , HH.td_ [ HH.span [ cls "badge badge-muted" ] [ HH.text (fromMaybe "open" inc.eventType) ] ]
      , HH.td_ [ renderRecipientWithBehavior behaviors Nothing inc.recipient sentToCtx ]
      , HH.td [ cls "mono" ] [ HH.text (fmtDelta item.deltaSecs) ]
      , HH.td_ [ evNode ]
      ]

renderMatchedPixelEvent :: forall m. Set.Set Int -> EventRow -> H.ComponentHTML Action () m
renderMatchedPixelEvent expanded ev =
  let
    isExp = Set.member ev.id expanded
    asnSuffix = case ev.asn of
      Just a -> " (AS" <> show a <> ")"
      Nothing -> ""
  in
    HH.div_
      [ HH.div_
          [ HH.strong_ [ HH.text (formatLocalTime ev.timeUtc) ]
          , HH.text " "
          , HH.span [ cls "small muted mono" ] [ HH.text ("(" <> ev.timeUtc <> ")") ]
          , case ev.path of
              Just p -> HH.span [ cls "small mono path-inline" ] [ HH.text p ]
              Nothing -> HH.text ""
          ]
      , HH.div [ cls "small" ]
          [ HH.span [ cls "mono" ] [ HH.text (fromMaybe "?" ev.ip) ]
          , HH.text (" · " <> formatGeo ev <> " · " <> fromMaybe "?" ev.isp <> asnSuffix)
          ]
      , renderProviderTags ev.tags
      , renderProxyList ev
      , HH.div
          [ cls (if isExp then "small muted mono ua-cell expanded" else "small muted mono ua-cell")
          , HP.title (fromMaybe "" ev.ua)
          , HE.onClick \_ -> ToggleExpandUa ev.id
          ]
          [ HH.text (fromMaybe "" ev.ua) ]
      , case ev.lang of
          Just l -> HH.div [ cls "small muted mono" ] [ HH.text ("Lang: " <> l) ]
          Nothing -> HH.text ""
      ]

renderSavedMailsuiteCard :: forall m. State -> H.ComponentHTML Action () m
renderSavedMailsuiteCard st =
  HH.div [ cls "card" ]
    [ HH.div [ cls "card-header" ]
        [ HH.h2 [ cls "card-title" ]
            [ HH.text "Saved Mailsuite Events"
            , HH.span [ cls "badge badge-muted" ] [ HH.text (show (Array.length st.savedMsEvents)) ]
            ]
        , HH.div [ cls "filter-row" ]
            [ HH.input
                [ cls "filter-input"
                , HP.type_ HP.InputText
                , HP.attr (H.AttrName "list") "pixels-datalist"
                , HP.placeholder "Filter by pixel (empty = all)"
                , HP.value st.savedMsFilterPixel
                , HE.onValueInput SetSavedMsFilter
                ]
            , HH.button
                [ cls "btn btn-sm"
                , HE.onClick \_ -> LoadSavedMailsuite
                ]
                [ HH.text "↻ Load" ]
            ]
        ]
    , HH.div [ cls "table-wrap" ]
        [ HH.table_
            [ HH.thead_
                [ HH.tr_
                    [ HH.th_ [ HH.text "ID" ]
                    , HH.th_ [ HH.text "Mailsuite Time" ]
                    , HH.th_ [ HH.text "Type" ]
                    , HH.th_ [ HH.text "Recipient" ]
                    , HH.th_ [ HH.text "Subject" ]
                    , HH.th_ [ HH.text "Linked Pixel / Event" ]
                    , HH.th_ []
                    ]
                ]
            , HH.tbody_ $
                if not st.savedMsLoaded then
                  [ HH.tr_ [ HH.td [ HP.colSpan 7, cls "muted" ] [ HH.text "Loading..." ] ] ]
                else if Array.null st.savedMsEvents then
                  [ HH.tr_ [ HH.td [ HP.colSpan 7, cls "muted" ] [ HH.text "No saved Mailsuite events" ] ] ]
                else
                  map (renderSavedMsRow st.behaviors st.pixels) st.savedMsEvents
            ]
        ]
    ]

renderSavedMsRow :: forall m. BehaviorMap -> Array PixelSummary -> MailsuiteEventRow -> H.ComponentHTML Action () m
renderSavedMsRow behaviors pixels r =
  let
    pixelRecipientCtx = r.pixelId >>= (\pid -> Array.find (\p -> p.id == pid) pixels) >>= _.recipient
    linkNode = case r.matchedEventId of
      Nothing -> HH.span [ cls "badge badge-amber" ] [ HH.text "Unmatched" ]
      Just eid ->
        HH.div_
          [ HH.span [ cls "badge badge-green" ] [ HH.text ("#" <> show eid) ]
          , HH.text " "
          , HH.span [ cls "mono" ] [ HH.text (fromMaybe "" r.pixelId) ]
          , HH.div [ cls "small muted mono" ]
              [ HH.text (fromMaybe "" r.eventIp <> " · " <> fromMaybe "" r.eventTimeUtc) ]
          ]
  in
    HH.tr_
      [ HH.td [ cls "mono muted" ] [ HH.text (show r.id) ]
      , HH.td [ cls "nowrap" ]
          [ HH.div_ [ HH.text (formatLocalTime r.timeUtc) ]
          , HH.div [ cls "small muted mono" ] [ HH.text r.timeUtc ]
          ]
      , HH.td_ [ HH.span [ cls "badge badge-muted" ] [ HH.text (fromMaybe "open" r.eventType) ] ]
      , HH.td_ [ renderRecipientWithBehavior behaviors r.recipientEmail r.recipient pixelRecipientCtx ]
      , HH.td [ cls "small col-subject" ] [ HH.text (fromMaybe "—" r.subject) ]
      , HH.td_ [ linkNode ]
      , HH.td_
          [ HH.button
              [ cls "btn btn-danger btn-sm"
              , HE.onClick \_ -> DeleteMailsuiteEvent r.id
              ]
              [ HH.text "Delete" ]
          ]
      ]

renderToast :: forall m. Maybe Toast -> H.ComponentHTML Action () m
renderToast Nothing = HH.text ""
renderToast (Just t) =
  let
    kindCls = case t.kind of
      ToastSuccess -> "toast success"
      ToastError -> "toast error"
      ToastInfo -> "toast"
  in
    HH.div [ cls kindCls ] [ HH.text t.message ]

maybe :: forall a b. b -> (a -> b) -> Maybe a -> b
maybe def _ Nothing = def
maybe _ f (Just x) = f x

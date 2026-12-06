// SPDX-License-Identifier: Apache-2.0
pragma solidity ^0.8.28;

/// @notice Minimal ERC-20 interface for QDay Aevum Testnet `tUSD8`.
interface IERC20 {
    function transfer(address to, uint256 value) external returns (bool);
    function transferFrom(address from, address to, uint256 value) external returns (bool);
}

/// @title AevumCoPVault
/// @notice Confirmation of Payee (CoP) registry, guarded `tUSD8` escrow, atomic batch
///         payroll, and linear-cliff streaming vesting on QDay Aevum Testnet (Chain ID 44005).
contract AevumCoPVault {
    IERC20 public immutable TUSD8;

    uint256 private _locked = 1;
    uint256 public nextPaymentId;
    uint256 public nextStreamId;

    struct PayeeRecord {
        bytes32 commitment;
        bytes32 handleHash;
        bool registered;
    }

    struct GuardedPayment {
        address payer;
        address payee;
        uint128 amount;
        uint64 expiry;
        bool settled;
    }

    struct VestingStream {
        address employer;
        address payee;
        uint128 total;
        uint128 claimed;
        uint64 start;
        uint64 cliff;
        uint64 end;
        bool revoked;
    }

    mapping(address => PayeeRecord) public payees;
    mapping(uint256 => GuardedPayment) public payments;
    mapping(uint256 => VestingStream) public streams;

    error ReentrantCall();
    error ZeroAddress();
    error ZeroAmount();
    error PayeeNotVerified();
    error InvalidSchedule();
    error InvalidBatch();
    error Unauthorized();
    error AlreadySettled();
    error NotExpired();
    error TransferFailed();

    event PayeeRegistered(address indexed payee, bytes32 indexed commitment, bytes32 handleHash);
    event GuardedPaymentCreated(uint256 indexed paymentId, address indexed payer, address indexed payee, uint256 amount, uint64 expiry);
    event GuardedPaymentClaimed(uint256 indexed paymentId, address indexed payee, uint256 amount);
    event GuardedPaymentCancelled(uint256 indexed paymentId, address indexed payer, uint256 amount);
    event BatchPayrollSettled(address indexed payer, uint256 count, uint256 totalAmount);
    event StreamCreated(uint256 indexed streamId, address indexed employer, address indexed payee, uint256 total, uint64 start, uint64 cliff, uint64 end);
    event StreamClaimed(uint256 indexed streamId, address indexed payee, uint256 amount);
    event StreamRevoked(uint256 indexed streamId, address indexed employer, uint256 vestedToPayee, uint256 refundedToEmployer);

    modifier nonReentrant() {
        if (_locked != 1) revert ReentrantCall();
        _locked = 2;
        _;
        _locked = 1;
    }

    constructor(address tusd8Token) {
        if (tusd8Token == address(0)) revert ZeroAddress();
        TUSD8 = IERC20(tusd8Token);
    }

    /// @notice Registers or updates the caller's CoP cryptographic identity commitment.
    function registerPayee(bytes32 commitment, bytes32 handleHash) external {
        if (commitment == bytes32(0)) revert PayeeNotVerified();
        payees[msg.sender] = PayeeRecord({
            commitment: commitment,
            handleHash: handleHash,
            registered: true
        });
        emit PayeeRegistered(msg.sender, commitment, handleHash);
    }

    /// @notice Returns true iff `payee` is registered and matches `expectedCommitment`.
    function verifyPayee(address payee, bytes32 expectedCommitment) public view returns (bool) {
        PayeeRecord storage rec = payees[payee];
        return rec.registered && rec.commitment == expectedCommitment;
    }

    /// @notice Locks `tUSD8` in guarded escrow only if `payee` passes on-chain CoP check.
    function createGuardedPayment(
        address payee,
        uint256 amount,
        bytes32 expectedCommitment,
        uint64 expiry
    ) external nonReentrant returns (uint256 paymentId) {
        if (payee == address(0)) revert ZeroAddress();
        if (amount == 0 || amount > type(uint128).max) revert ZeroAmount();
        if (!verifyPayee(payee, expectedCommitment)) revert PayeeNotVerified();
        if (expiry <= block.timestamp) revert InvalidSchedule();

        paymentId = nextPaymentId++;
        payments[paymentId] = GuardedPayment({
            payer: msg.sender,
            payee: payee,
            amount: uint128(amount),
            expiry: expiry,
            settled: false
        });

        _safeTransferFrom(msg.sender, address(this), amount);
        emit GuardedPaymentCreated(paymentId, msg.sender, payee, amount, expiry);
    }

    /// @notice Verified payee confirms and claims escrowed `tUSD8`.
    function confirmAndClaim(uint256 paymentId) external nonReentrant {
        GuardedPayment storage p = payments[paymentId];
        if (p.settled) revert AlreadySettled();
        if (msg.sender != p.payee) revert Unauthorized();

        p.settled = true;
        uint256 amt = p.amount;
        _safeTransfer(p.payee, amt);
        emit GuardedPaymentClaimed(paymentId, p.payee, amt);
    }

    /// @notice Payer reclaims expired, unclaimed `tUSD8` escrow safely.
    function cancelExpired(uint256 paymentId) external nonReentrant {
        GuardedPayment storage p = payments[paymentId];
        if (p.settled) revert AlreadySettled();
        if (msg.sender != p.payer) revert Unauthorized();
        if (block.timestamp < p.expiry) revert NotExpired();

        p.settled = true;
        uint256 amt = p.amount;
        _safeTransfer(p.payer, amt);
        emit GuardedPaymentCancelled(paymentId, p.payer, amt);
    }

    /// @notice Atomically settles verified multi-recipient payroll in `tUSD8`.
    ///         Reverts the entire batch if any single recipient fails CoP verification.
    function batchGuardedPay(
        address[] calldata recipients,
        uint256[] calldata amounts,
        bytes32[] calldata commitments
    ) external nonReentrant {
        uint256 n = recipients.length;
        if (n == 0 || amounts.length != n || commitments.length != n) revert InvalidBatch();

        uint256 total = 0;
        for (uint256 i = 0; i < n; ++i) {
            address r = recipients[i];
            uint256 a = amounts[i];
            if (r == address(0)) revert ZeroAddress();
            if (a == 0) revert ZeroAmount();
            if (!verifyPayee(r, commitments[i])) revert PayeeNotVerified();
            total += a;
            _safeTransferFrom(msg.sender, r, a);
        }

        emit BatchPayrollSettled(msg.sender, n, total);
    }

    /// @notice Creates a CoP-verified linear-cliff `tUSD8` vesting stream.
    function createStream(
        address payee,
        uint256 totalAmount,
        bytes32 expectedCommitment,
        uint64 start,
        uint64 cliff,
        uint64 end
    ) external nonReentrant returns (uint256 streamId) {
        if (payee == address(0)) revert ZeroAddress();
        if (totalAmount == 0 || totalAmount > type(uint128).max) revert ZeroAmount();
        if (!verifyPayee(payee, expectedCommitment)) revert PayeeNotVerified();
        if (start > cliff || cliff > end || end == start) revert InvalidSchedule();

        streamId = nextStreamId++;
        streams[streamId] = VestingStream({
            employer: msg.sender,
            payee: payee,
            total: uint128(totalAmount),
            claimed: 0,
            start: start,
            cliff: cliff,
            end: end,
            revoked: false
        });

        _safeTransferFrom(msg.sender, address(this), totalAmount);
        emit StreamCreated(streamId, msg.sender, payee, totalAmount, start, cliff, end);
    }

    /// @notice Computes currently vested `tUSD8` micro-units for `streamId`.
    function vestedOf(uint256 streamId) public view returns (uint256) {
        VestingStream storage s = streams[streamId];
        if (s.total == 0 || block.timestamp < s.cliff) return 0;
        if (block.timestamp >= s.end) return s.total;
        uint256 elapsed = block.timestamp - s.start;
        uint256 duration = s.end - s.start;
        return (uint256(s.total) * elapsed) / duration;
    }

    /// @notice Computes currently claimable `tUSD8` micro-units for `streamId`.
    function claimableOf(uint256 streamId) public view returns (uint256) {
        VestingStream storage s = streams[streamId];
        if (s.revoked) return 0;
        uint256 vested = vestedOf(streamId);
        return vested > s.claimed ? vested - s.claimed : 0;
    }

    /// @notice Payee withdraws vested `tUSD8` accrued so far.
    function claimStream(uint256 streamId) external nonReentrant {
        VestingStream storage s = streams[streamId];
        if (msg.sender != s.payee) revert Unauthorized();
        uint256 amount = claimableOf(streamId);
        if (amount == 0) revert ZeroAmount();

        s.claimed += uint128(amount);
        _safeTransfer(s.payee, amount);
        emit StreamClaimed(streamId, s.payee, amount);
    }

    /// @notice Employer revokes stream: sends remaining vested balance to payee and refunds unvested to employer.
    function revokeStream(uint256 streamId) external nonReentrant {
        VestingStream storage s = streams[streamId];
        if (msg.sender != s.employer) revert Unauthorized();
        if (s.revoked) revert AlreadySettled();

        uint256 vested = vestedOf(streamId);
        uint256 dueToPayee = vested > s.claimed ? vested - s.claimed : 0;
        uint256 refund = uint256(s.total) - vested;

        s.revoked = true;
        s.claimed = uint128(vested);

        if (dueToPayee > 0) _safeTransfer(s.payee, dueToPayee);
        if (refund > 0) _safeTransfer(s.employer, refund);
        emit StreamRevoked(streamId, s.employer, dueToPayee, refund);
    }

    function _safeTransfer(address to, uint256 value) private {
        (bool ok, bytes memory ret) = address(TUSD8).call(
            abi.encodeWithSelector(IERC20.transfer.selector, to, value)
        );
        if (!ok || (ret.length != 0 && !abi.decode(ret, (bool)))) revert TransferFailed();
    }

    function _safeTransferFrom(address from, address to, uint256 value) private {
        (bool ok, bytes memory ret) = address(TUSD8).call(
            abi.encodeWithSelector(IERC20.transferFrom.selector, from, to, value)
        );
        if (!ok || (ret.length != 0 && !abi.decode(ret, (bool)))) revert TransferFailed();
    }
}
